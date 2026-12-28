//! Controller layouts: button remaps, stick modes and gyro aiming, per game and per player (the file is
//! `lco_desktop::layout::Layouts`), and the hooks that tell `lco_desktop::layout_apply` which game is in
//! front. The pages are forms: "Controller layout" on a game's menu, "Controller layout" in Settings.
//! Every change is written at once; there is no save step. The model (`Ed`, `Ctx`, `rows`) is pure so that
//! it is tested without a window. SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_core::pad_combo::PadButton;
use lco_desktop::inputplumber::{self, Fake, Plumber};
use lco_desktop::layout::{
    self, ActionLayer, ActionSet, Activation, Gate, GyroCfg, GyroMode, LayerMode, Layouts,
    MAX_CHORD, MAX_ENTRIES, MAX_LAYERS, MAX_MENUS, MAX_SETS, MIN_ENTRIES, MenuEntry, MenuStick,
    MouseBtn, PlayerLayout, Remap, Space, StickMode, Target, VirtualMenu, slot_key,
};
use lco_desktop::layout_apply::{self, Active, Report};
use lco_desktop::layout_profile::LcoFeatures;
use lco_desktop::profile_rows::{self, ProfileOp};
use std::sync::OnceLock;
use std::sync::mpsc;

mod menus;
mod model;
pub(super) mod rows;
#[cfg(test)]
mod tests;
mod worker;

pub(super) use model::ProfileRef;
use model::*;
pub use worker::release_pads;
use worker::*;
/// the writer thread's inbox
type WriteTx = mpsc::Sender<(Write, Vec<PadButton>)>;

/// What the writer thread is asked to do to the file.
enum Write {
    /// a change on an editor page
    Ed(Ed),
    /// a change of the profiles or of the slot table
    Op(ProfileOp),
}

pub(super) use worker::{front_after_overlay, heir_after};

/// Is a layout page on top: a game's (route "properties", params "layout:<key>") or one of Settings'
/// (route "settings" on a `controllers-*` form)?
pub(super) fn is_layout_place(route: &str, params: &str, form: &str) -> bool {
    (route == "properties" && params.starts_with("layout:"))
        || (route == "settings" && form.starts_with("controllers-"))
}

/// Is the "Controller layouts" form the one shown? `route` is what is on top of the stack, which is still the page the user
/// came from while `go` draws the form (`opening`).
fn profiles_form_here(route: &str, opening: bool, form: &str) -> bool {
    (route == "settings" || opening) && form == "controller-layouts"
}

/// Is the editor bound for the place `params` of the "properties" route: a game's profile is "layout:<key>" of the game
/// that is bound, a global profile "layout:" with a profile bound and no game.
fn editor_ready(game_key: Option<&str>, has_profile: bool, params: &str) -> bool {
    match game_key {
        Some(k) => params.strip_prefix("layout:") == Some(k),
        None => params == "layout:" && has_profile,
    }
}

/// What the layouts file calls a game of the library: Lutris may give it another number some day.
fn stable_id(r: &Row) -> String {
    if r.appid.is_empty() {
        format!("lutris:{}", r.slug)
    } else {
        format!("{}:{}", r.service, r.appid)
    }
}

/// The name at the top right of the editor: the profile and what it is for ("Default · all games", "Pro · Blue Harbor").
/// A profile that is not there (deleted under the editor) is shown as the Default profile.
fn profile_title(l: &Layouts, p: &ProfileRef, game_name: Option<&str>) -> String {
    let (name, whose) = match &p.scope {
        layout::Scope::Global => (
            p.id.as_ref()
                .and_then(|id| l.global.profiles.get(id))
                .map_or("Default", |x| x.name.as_str()),
            "all games",
        ),
        layout::Scope::Game { key, name } => (
            p.id.as_ref()
                .and_then(|id| l.games.get(key).and_then(|g| g.profiles.get(id)))
                .map_or("Default", |x| x.name.as_str()),
            game_name.unwrap_or(name),
        ),
    };
    format!("{name} · {whose}")
}

/// What the text entry of "lay-name" names.
#[derive(Clone, Copy)]
enum Naming {
    /// a set, a layer or a virtual menu
    Part(Part),
    /// the label of entry `.1` of virtual menu `.0`
    Label(usize, usize),
}

/// The game a page is for.
#[derive(Clone, PartialEq)]
pub(super) struct GameRef {
    key: String,
    stable: String,
    name: String,
}

/// What a page of the controller layouts was opened for: kept with its place, for another page of them on top binds the
/// one editor to something else (`live/under.rs`).
#[derive(Clone, PartialEq)]
pub(super) struct Bound {
    game: Option<GameRef>,
    profile: Option<ProfileRef>,
    profiles_for: Option<GameRef>,
}

#[derive(Default)]
pub(super) struct Lay {
    game: RefCell<Option<GameRef>>,
    page: Cell<Page>,
    /// who is edited in a game's page, and in Settings
    player: Cell<usize>,
    settings_player: Cell<usize>,
    /// the action set and layer the pages edit, and the virtual menu open on the Virtual menus page
    set: Cell<usize>,
    layer: Cell<Option<usize>>,
    menu: Cell<Option<usize>>,
    /// what the text entry names, and what the question deletes
    naming: RefCell<Option<Naming>>,
    deleting: RefCell<Option<Part>>,
    env: RefCell<Option<Env>>,
    env_at: Cell<Option<Instant>>,
    reading: Cell<bool>,
    lays: RefCell<Option<Layouts>>,
    /// writes that the writer thread has not done yet
    pending: Cell<usize>,
    /// a write failed, or a reload was skipped while writes were on their way: the cache is read again
    /// once the writer is idle
    stale: Cell<bool>,
    /// where the pages were last shown (a game's key, or Settings): another place starts afresh
    place: RefCell<String>,
    /// the "Reset" question is about turning Own layout off
    own_off: Cell<bool>,
    writer: RefCell<Option<WriteTx>>,
    /// the games that were running at the last look
    was: RefCell<Vec<String>>,
    /// the profile the editor (route "properties") is bound to; the pages of Settings always edit the Default one
    profile: RefCell<Option<ProfileRef>>,
    /// what the text entry "profile-name" is for
    profile_naming: RefCell<Option<(order::Named, layout::Scope)>>,
    /// the profile the "profile-delete" question is about, and what it said
    profile_deleting: RefCell<Option<(layout::Scope, String, String)>>,
    /// the game whose profiles the "Controller layouts" form shows (`None`: the global ones)
    profiles_for: RefCell<Option<GameRef>>,
    /// a page of the settings is being opened: `go` draws it before the place is pushed, so the first draw must not
    /// look at the page that is still on top
    pub(super) opening: Cell<bool>,
}

impl Lay {
    /// Back to the default set, no layer and no menu open: what another layout (a player or a game) has
    /// is not what these indexes were for.
    fn reset_scope(&self) {
        self.set.set(0);
        self.layer.set(None);
        self.menu.set(None);
    }
    /// The set, layer and menu held to what `full` has: an index past the end points at nothing now.
    fn clamp_scope(&self, full: &PlayerLayout) {
        if self.set.get() > full.sets.len() {
            self.set.set(0);
            self.layer.set(None);
        }
        let layers = layers_of(full, self.set.get()).len();
        if self.layer.get().is_some_and(|k| k >= layers) {
            self.layer.set(None);
        }
        if self.menu.get().is_some_and(|m| m >= full.menus.len()) {
            self.menu.set(None);
        }
    }
}

/// Where the pad at `at` of `old` is in `new` (the picker's pads start at `off`): `None` when it is gone.
fn pad_place(at: usize, off: usize, old: &[PadEnv], new: &[PadEnv]) -> Option<usize> {
    if at < off {
        return Some(at);
    }
    let key = &old.get(at - off)?.key;
    new.iter().position(|p| &p.key == key).map(|i| i + off)
}

/// Does the press at `id` make, rename or delete a set, a layer, a menu or one of its slices?
fn edits_a_part(id: &str) -> bool {
    matches!(
        id,
        "lay:set:new"
            | "lay:set:rename"
            | "lay:set:delete"
            | "lay:layer:new"
            | "lay:layer:rename"
            | "lay:layer:delete"
            | "vm:new"
            | "vm:name"
            | "vm:delete"
            | "vm:add"
    ) || (id.starts_with("vm:e:") && (id.ends_with(":label") || id.ends_with(":del")))
}

/// The writer thread's inbox in `slot`, made at the first change. The read borrow of `slot` ends before
/// the write: a `borrow()` kept alive through a closure that did `borrow_mut()` panicked the first change of
/// every session ("RefCell already borrowed").
fn writer_of(slot: &RefCell<Option<WriteTx>>) -> WriteTx {
    let known = slot.borrow().clone();
    match known {
        Some(tx) => tx,
        None => {
            let (tx, rx) = mpsc::channel::<(Write, Vec<PadButton>)>();
            std::thread::spawn(move || {
                for (w, combo) in rx {
                    let (ok, op) = match w {
                        Write::Ed(ed) => {
                            (Layouts::save_locked(|l| ed.apply(l, &combo)).is_ok(), false)
                        }
                        Write::Op(op) => (
                            Layouts::save_locked(|l| op.apply(l).is_ok()).is_ok_and(|x| x),
                            true,
                        ),
                    };
                    post(move |h| {
                        h.layout_written(ok);
                        if op {
                            h.layout_after_op();
                        }
                    });
                }
            });
            *slot.borrow_mut() = Some(tx.clone());
            tx
        }
    }
}

impl Live {
    // ---- the hooks that say who is in front

    /// Change `ACTIVE` and make the pads match, off the UI thread. Not in a trial: nothing there owns pads.
    pub(super) fn layout_reconcile(self: &Rc<Live>, f: impl FnOnce(&mut Active) + Send + 'static) {
        if self.trial {
            f(&mut lock_active());
            self.browser_strip_sync();
            return;
        }
        // who is in front changed: the browser's tab strip follows it
        let done: Box<dyn FnOnce(Report) + Send> = Box::new(|rep| {
            if toast_worthy(&rep) {
                post(|h| h.toast("Layout not applied"));
            }
            post(|h| h.browser_strip_sync());
        });
        send_job(Job {
            f: Box::new(f),
            done: Some(done),
        });
    }

    /// As [`Live::layout_reconcile`], then `then` on the UI thread with what the pass did.
    pub(super) fn layout_reconcile_then(
        self: &Rc<Live>,
        f: impl FnOnce(&mut Active) + Send + 'static,
        then: impl FnOnce(&Rc<Live>, Report) + Send + 'static,
    ) {
        if self.trial {
            f(&mut lock_active());
            self.browser_strip_sync();
            then(self, Report::IpOff);
            return;
        }
        let done: Box<dyn FnOnce(Report) + Send> = Box::new(move |rep| {
            if toast_worthy(&rep) {
                post(|h| h.toast("Layout not applied"));
            }
            post(move |h| {
                h.browser_strip_sync();
                then(h, rep)
            });
        });
        send_job(Job {
            f: Box::new(f),
            done: Some(done),
        });
    }

    /// The console window got or lost the focus: a game in front owns the pads, the console does not.
    /// Known limit: only the console's own focus is seen, so the game's layout also applies while some
    /// other window (not the game's) is in front.
    pub(super) fn layout_focus(self: &Rc<Live>, on: bool) {
        if self.overlay_child() {
            return;
        }
        let a = layout_apply::active();
        if a.ui_front == on && a.game.is_none() {
            return;
        }
        self.layout_reconcile(move |a| a.ui_front = on);
    }

    /// The games that run changed: the newest owns the pads, and none does when none is left.
    pub(super) fn layout_games(self: &Rc<Live>) {
        let now: Vec<String> = self
            .running_keys()
            .iter()
            .filter_map(|k| self.stable_of(k))
            .collect();
        let was = std::mem::replace(&mut *self.layout.was.borrow_mut(), now.clone());
        let a = layout_apply::plan(&was, &now, &layout_apply::active());
        if layout_apply::apply_action(&a) {
            self.layout_reconcile(|_| {});
        }
    }

    /// The id that names a game in the layouts file.
    pub(super) fn stable_of(&self, key: &str) -> Option<String> {
        // an app of the Apps channel is named by its own key ("app:youtube")
        if lco_core::apps::is_key(key) {
            return Some(key.to_string());
        }
        let rows = self.rows.borrow();
        rows.iter().find(|r| r.key == key).map(stable_id)
    }

    /// The game that the layouts file calls `stable`.
    fn game_of(&self, stable: &str) -> Option<GameRef> {
        let key = if lco_core::apps::is_key(stable) {
            stable.to_owned()
        } else {
            let rows = self.rows.borrow();
            rows.iter().find(|r| stable_id(r) == stable)?.key.clone()
        };
        Some(GameRef {
            name: self.name_of(&key),
            stable: stable.to_owned(),
            key,
        })
    }

    // ---- the pages

    /// The editor is on top, and no page of the settings is being opened over it.
    pub(super) fn layout_game_page(&self) -> bool {
        let t = self.top();
        !self.layout.opening.get()
            && is_layout_place(&t.route, &t.params, "")
            && t.route == "properties"
    }
    /// Any layout page is on top: a game's, or one of Settings'.
    pub(super) fn on_layout(&self) -> bool {
        let t = self.top();
        is_layout_place(&t.route, &t.params, self.form_now().0)
    }
    /// Is the editor bound for the place `params` of the "properties" route? A game's profile is "layout:<key>", a
    /// global profile "layout:" (no game: the heading names the profile and "all games").
    pub(super) fn layout_ready(&self, params: &str) -> bool {
        editor_ready(
            self.layout.game.borrow().as_ref().map(|g| g.key.as_str()),
            self.layout.profile.borrow().is_some(),
            params,
        )
    }
    pub(super) fn layout_bound(&self) -> Bound {
        Bound {
            game: self.layout.game.borrow().clone(),
            profile: self.layout.profile.borrow().clone(),
            profiles_for: self.layout.profiles_for.borrow().clone(),
        }
    }
    /// B came back to a page opened for `b`: when another one bound the editor since, it is bound again, on its first page.
    pub(super) fn layout_rebind(&self, b: &Bound) {
        if *b == self.layout_bound() {
            return;
        }
        *self.layout.game.borrow_mut() = b.game.clone();
        *self.layout.profile.borrow_mut() = b.profile.clone();
        *self.layout.profiles_for.borrow_mut() = b.profiles_for.clone();
        self.layout.reset_scope();
        self.layout.page.set(Page::Buttons);
        self.layout.settings_player.set(0);
        self.layout_profile_gone();
    }
    fn layout_page_now(&self) -> Page {
        if self.layout_game_page() {
            return self.layout.page.get();
        }
        let id = self.form_now().0;
        id.strip_prefix("controllers-")
            .and_then(Page::from_id)
            .unwrap_or_default()
    }
    fn lays_now(&self) -> std::cell::Ref<'_, Layouts> {
        if self.layout.lays.borrow().is_none() {
            *self.layout.lays.borrow_mut() = Some(Layouts::load());
        }
        std::cell::Ref::map(self.layout.lays.borrow(), |o| {
            o.as_ref().expect("loaded above")
        })
    }
    /// The layouts that count now. The overlay writes the file too; a trial does not write it.
    pub(super) fn layouts_in_force(&self) -> Layouts {
        if self.trial || self.layout.pending.get() > 0 {
            self.lays_now().clone()
        } else {
            layout_apply::current_layouts()
        }
    }
    /// Read the file again, unless a write of ours is on its way.
    pub(super) fn layout_reload(&self) {
        if self.layout.pending.get() == 0 {
            *self.layout.lays.borrow_mut() = Some(Layouts::load());
            self.layout.stale.set(false);
        } else {
            self.layout.stale.set(true);
        }
    }
    /// The pages are shown for `place`: the set, layer and menu of another place are not theirs.
    fn layout_place(&self, place: &str) {
        if *self.layout.place.borrow() != place {
            *self.layout.place.borrow_mut() = place.to_string();
            self.layout.reset_scope();
        }
    }
    /// Run `f` with what the page is shown for.
    fn layout_ctx<R>(&self, f: impl FnOnce(&Ctx) -> R) -> R {
        let combo = self.shared.combo();
        let game = self.layout.game.borrow().clone();
        let in_game = self.layout_game_page();
        let env = self.layout.env.borrow();
        let lays = self.lays_now();
        let ctx = Ctx {
            env: env.as_ref(),
            lays: &lays,
            game: game
                .as_ref()
                .filter(|_| in_game)
                .map(|g| (g.stable.as_str(), g.name.as_str())),
            player: if in_game {
                self.layout.player.get()
            } else {
                self.layout.settings_player.get()
            },
            combo: &combo,
            set: self.layout.set.get(),
            layer: self.layout.layer.get(),
            menu: self.layout.menu.get(),
            // Settings edit the Default profile, also over an open editor: that one keeps its own for when B comes back
            profile: if in_game {
                self.layout.profile.borrow().clone()
            } else {
                Some(ProfileRef::default_profile())
            },
        };
        f(&ctx)
    }
    /// A layout page shows a layout that is not the person's own: nothing on it can be changed.
    pub(super) fn layout_read_only(&self) -> bool {
        self.on_layout() && self.layout_ctx(|c| !c.cur().1)
    }
    fn layout_now(&self) -> Vec<LRow> {
        let page = self.layout_page_now();
        self.layout_ctx(|c| page_rows(page, c))
    }

    fn lrow_value(&self, r: &LRow, brief: &str) -> Value {
        let mut f: Vec<(&str, Value)> = vec![
            ("help", s(&r.help)),
            ("enabled", b(r.enabled)),
            ("inherited", b(r.inherited)),
            // tells the list these are inherited layout rows (the theme draws them lighter)
            ("inherited-from", s(if r.inherited { "layout" } else { "" })),
            ("badge", s(&r.badge)),
            // the short summary that the side of a closed page shows instead of every row
            ("default-text", s(brief)),
            // the sign before the row (theme API 1.14, `FormRow.glyph`)
            ("glyph", s(row_glyph(&r.id))),
            // the part of the controller it is about (theme API 1.44, `FormRow.pad-lit`)
            ("pad-lit", n(f64::from(row_lit(&r.id)))),
        ];
        match r.kind {
            "info" => f.push(("text", s(&r.text))),
            // a heading: the label is all it has
            "section" => {}
            "toggle" => f.push(("flag", b(r.flag))),
            "choice" => {
                f.push(("choices", self.choices_noted(&r.choices, &r.notes)));
                f.push(("selected", n(r.selected as f64)));
                f.push(("text", s(&r.text)));
            }
            "slider" => {
                f.push(("num", n(r.num)));
                f.push(("min", n(r.min)));
                f.push(("max", n(r.max)));
                f.push(("step", n(r.step)));
                f.push(("unit", s(&r.unit)));
            }
            // a button that has something to list (the preview of a menu)
            "button" if !r.choices.is_empty() => {
                f.push(("choices", self.choices(&r.choices)));
                // the menu's name, for the middle of the ring
                f.push(("text", s(&r.text)));
                // the menu's "Middle cancels", for the ring's middle
                f.push(("flag", b(r.flag)));
            }
            _ => {}
        }
        self.row(&r.id, r.kind, &r.label, &f)
    }

    /// Choice values; a choice with a note is greyed and says why.
    fn choices_noted(&self, l: &[(String, String)], notes: &[String]) -> Value {
        if notes.is_empty() {
            return self.choices(l);
        }
        rows(
            l.iter()
                .enumerate()
                .map(|(i, (id, label))| {
                    let note = notes.get(i).map_or("", |x| x.as_str());
                    self.made(
                        "choice",
                        &[
                            ("id", s(id)),
                            ("label", s(label)),
                            ("detail", s(note)),
                            ("enabled", b(note.is_empty())),
                        ],
                    )
                })
                .collect(),
        )
    }

    /// The page's rows as values; the first carries the summary.
    fn layout_values(&self) -> Vec<Value> {
        let (page, rows) = (self.layout_page_now(), self.layout_now());
        let brief = if page == Page::Layout {
            let (sets, _, menus) = self.layout_counts();
            parts_summary(sets, menus)
        } else {
            summary(page, &rows)
        };
        rows.iter()
            .enumerate()
            .map(|(i, r)| self.lrow_value(r, if i == 0 { &brief } else { "" }))
            .collect()
    }

    /// The rows of the page for `show_form`; the pads are looked at again if it has been a while.
    pub(super) fn layout_rows(&self) -> Vec<Value> {
        self.layout_env_refresh();
        self.layout_place("settings");
        self.layout_values()
    }

    /// A game's page: the form with its six pages.
    pub(super) fn layout_show(&self) {
        let g = self.layout.game.borrow().clone();
        let profile = self.layout.profile.borrow().clone();
        // a global profile has no game: its place is the profile, and its form id has no key
        let (key, place) = match (&g, &profile) {
            (Some(g), _) => (g.key.clone(), format!("game:{}", g.key)),
            (None, Some(p)) => (
                String::new(),
                format!("profile:{}", p.id.as_deref().unwrap_or("default")),
            ),
            (None, None) => return,
        };
        self.layout_env_refresh();
        self.layout_place(&place);
        let page = self.layout.page.get();
        let list = self.layout_values();
        let subtitle = self.layout_subtitle(profile.as_ref(), g.as_ref());
        let form = self.made(
            "form",
            &[
                ("id", s(&format!("properties:layout:{key}"))),
                ("title", s("Controller layout")),
                ("subtitle", s(&subtitle)),
                ("footer", s("")),
                (
                    "page-icons",
                    rows(Page::ALL.iter().map(|_| s("")).collect()),
                ),
                (
                    "pages",
                    rows(Page::ALL.iter().map(|p| s(p.title())).collect()),
                ),
                (
                    "page",
                    n(Page::ALL.iter().position(|p| *p == page).unwrap_or(0) as f64),
                ),
                (
                    "page-ids",
                    rows(Page::ALL.iter().map(|p| s(p.id())).collect()),
                ),
                ("rows", rows(list)),
                ("dirty", b(false)),
                ("save-label", s("")),
                ("can-save", b(false)),
            ],
        );
        self.form_current(form);
    }

    /// The controller a theme draws beside the layout (`Form.pad-model`, 1.44): the pad the layout is for, else the one in
    /// use, and one shaped like an Xbox pad when none is there.
    pub(super) fn layout_pad_model(&self) -> String {
        let of = self.layout_ctx(|c| c.pad().map(|p| p.model.to_owned()));
        let model = of.unwrap_or_else(|| self.pad_model_in_use());
        if model.is_empty() {
            "xbox".into()
        } else {
            model
        }
    }

    /// The name at the top right of the editor: the profile and what it is for ("Default · all games", "Pro · Blue Harbor").
    /// A page without a profile (a game's page opened by a step) names its game.
    fn layout_subtitle(&self, profile: Option<&ProfileRef>, game: Option<&GameRef>) -> String {
        let Some(p) = profile else {
            return game.map(|g| g.name.clone()).unwrap_or_default();
        };
        profile_title(&self.lays_now(), p, game.map(|g| g.name.as_str()))
    }

    /// Show the page again, wherever it is.
    pub(super) fn layout_redraw(&self) {
        if self.layout_game_page() {
            self.layout_show();
        } else if self.on_layout() {
            self.show_form();
        }
    }

    pub(super) fn layout_page(&self, id: &str) {
        if let Some(p) = Page::from_id(id) {
            self.layout.page.set(p);
        }
        self.layout_show();
    }

    /// The pad of the game's page: the page at `i` of the list.
    pub(super) fn layout_page_at(&self, i: usize) {
        if let Some(p) = Page::ALL.get(i) {
            self.layout.page.set(*p);
        }
        self.layout_show();
    }

    // ---- what is there

    /// Look at the pads again, off the UI thread: not more often than every 3 s.
    fn layout_env_refresh(&self) {
        let fresh = self
            .layout
            .env_at
            .get()
            .is_some_and(|t| t.elapsed() < Duration::from_secs(3));
        if self.layout.reading.get() || fresh {
            return;
        }
        self.layout.reading.set(true);
        self.layout.env_at.set(Some(Instant::now()));
        let prev = self.layout.env.borrow().clone();
        let demo = self.trial;
        std::thread::spawn(move || {
            let mut guard = ReadGuard(false);
            let env = read_env(prev.as_ref(), demo);
            guard.0 = true;
            post(move |h| h.layout_env_done(env, |_| {}));
        });
    }

    fn layout_env_done(&self, env: Env, then: impl FnOnce(&Env)) {
        self.layout.reading.set(false);
        let changed = self.layout.env.borrow().as_ref() != Some(&env);
        then(&env);
        if changed {
            self.layout_follow_pads(&env);
        }
        *self.layout.env.borrow_mut() = Some(env);
        if changed {
            self.layout_redraw();
        }
        self.layout_env_later();
    }

    /// The pads changed: whoever was picked stays picked, by key. A pad that is gone gives way to the
    /// first entry, and the set, layer and menu of its layout go with it.
    fn layout_follow_pads(&self, env: &Env) {
        let Some(old) = self.layout.env.borrow().clone() else {
            return;
        };
        // the first read: there was nothing to follow
        if old.pads.is_empty() {
            return;
        }
        let in_game = self.layout_game_page();
        // a game's picker is the pads; Settings' has "All controllers" before them
        for (cell, off, here) in [
            (&self.layout.player, 0, in_game),
            (&self.layout.settings_player, 1, !in_game),
        ] {
            match pad_place(cell.get(), off, &old.pads, &env.pads) {
                Some(i) => cell.set(i),
                None => {
                    cell.set(0);
                    // the set, layer and menu belong to the page that is shown
                    if here {
                        self.layout.reset_scope();
                    }
                }
            }
        }
    }

    /// The pads are looked at again in 3 s while a layout page stays open: a pad plugged in shows up
    /// without a press.
    fn layout_env_later(&self) {
        if !self.on_layout() {
            return;
        }
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_secs(3));
            post(|h| {
                if h.on_layout() {
                    h.layout_env_refresh();
                }
            });
        });
    }

    /// Is InputPlumber known to be off or missing? Then what to say about it. (Not known yet: no.)
    pub(super) fn layout_no_ip(&self) -> Option<&'static str> {
        let e = self.layout.env.borrow();
        e.as_ref()
            .filter(|e| !e.ip)
            .map(|e| no_ip_words(e.installed).0)
    }

    /// The menu row of a game: its pads are looked at, so that the next menu knows about InputPlumber.
    pub(super) fn layout_warm(&self) {
        self.layout_env_refresh();
    }

    /// "Controller layouts" of a game's menu: the profiles form of that game, where it pins the Default profile,
    /// a global profile or one of its own for each player.
    pub(super) fn layout_open(self: &Rc<Live>, key: &str) {
        if self.running_keys().iter().any(|k| k == key) {
            self.refuse(if self.shared.overlay_on() {
                "Change the layout of a running game in the overlay."
            } else {
                "A running game's layout is changed in the overlay, which is off."
            });
            return;
        }
        self.layout_profiles_open_game(key);
    }

    // ---- the layout profiles

    /// The rows of the profile page of table slot `slot` (0 = Player 1), global scope.
    pub(super) fn layout_profile_rows(&self, slot: u32) -> Vec<lco_desktop::pad_page::Row> {
        profile_rows::profile_rows(&self.lays_now(), None, slot)
    }

    /// The rows that pick what a new profile starts from.
    pub(super) fn layout_template_rows(&self) -> Vec<lco_desktop::pad_page::Row> {
        profile_rows::template_rows(&self.lays_now())
    }

    /// What the first `n` slots of the global table say ("Default", a profile's name), for the Controller order page.
    pub(super) fn layout_slot_texts(&self, n: usize) -> Vec<String> {
        profile_rows::slot_texts(&self.lays_now(), None, n)
    }

    /// The profile the editor opens on for table slot `slot`: the global profile it uses, else the Default one.
    pub(super) fn layout_slot_profile(&self, slot: u32) -> ProfileRef {
        match profile_rows::in_use(&self.lays_now(), None, slot) {
            layout::SlotRef::Global(id) => ProfileRef {
                scope: layout::Scope::Global,
                id: Some(id),
            },
            _ => ProfileRef::default_profile(),
        }
    }

    /// A change of the profiles: in the cached layouts at once (the error is said), in the file by the writer
    /// thread; the pads follow once it is written ([`Live::layout_after_op`]).
    pub(super) fn layout_profile_op(self: &Rc<Live>, op: ProfileOp) -> Option<profile_rows::Done> {
        if self.lays_now().read_only {
            self.refuse("The layouts file is from a newer version.");
            return None;
        }
        let done = {
            let mut l = self.layout.lays.borrow_mut();
            op.apply(l.get_or_insert_with(Layouts::load))
        };
        let done = match done {
            Ok(d) => d,
            Err(why) => {
                self.refuse(&why);
                return None;
            }
        };
        if !self.trial {
            self.layout.pending.set(self.layout.pending.get() + 1);
            let _ = writer_of(&self.layout.writer).send((Write::Op(op), Vec::new()));
        }
        self.layout_profile_gone();
        Some(done)
    }

    /// The profile the editor is bound to was deleted: the editor goes back to the Default profile.
    fn layout_profile_gone(&self) {
        let gone = {
            let l = self.lays_now();
            self.layout.profile.borrow().as_ref().is_some_and(|p| {
                p.id.as_ref().is_some_and(|id| match &p.scope {
                    layout::Scope::Global => !l.global.profiles.contains_key(id),
                    layout::Scope::Game { key, .. } => !l
                        .games
                        .get(key)
                        .is_some_and(|g| g.profiles.contains_key(id)),
                })
            })
        };
        if gone {
            *self.layout.profile.borrow_mut() = None;
        }
    }

    /// A profile op reached the file: the pads are put on the profiles of their slots, and the pages that show
    /// them are drawn again.
    pub(super) fn layout_after_op(self: &Rc<Live>) {
        self.layout_reconcile(|_| {});
        self.order_profiles_changed();
        self.layout_profiles_redraw();
    }

    /// The text entry for a profile name: a new profile (from `template`) or the new name of `id`.
    pub(super) fn layout_profile_name(self: &Rc<Live>, named: order::Named) {
        let scope = self.layout_profiles_scope();
        self.layout_profile_name_in(named, scope);
    }

    /// The same, for a profile that lives in `scope` (a game's form also lists the global profiles, which are
    /// renamed in the global table, not in the game's).
    fn layout_profile_name_in(self: &Rc<Live>, named: order::Named, scope: layout::Scope) {
        let now = match &named {
            order::Named::New(_) => String::new(),
            order::Named::Rename(id) => {
                let game = Self::scope_key(&scope);
                profile_rows::name_of(
                    &self.lays_now(),
                    game.as_deref(),
                    &Self::profile_ref(&scope, id),
                )
            }
        };
        *self.layout.profile_naming.borrow_mut() = Some((named, scope));
        self.ask_text(&(
            "profile-name".into(),
            "Name the profile".into(),
            "Up to 24 characters.".into(),
            now,
        ));
    }

    /// The text entry of "profile-name" was committed.
    pub(super) fn layout_profile_named(self: &Rc<Live>, v: &str) {
        self.sound("accept-layer");
        self.close_layer();
        let Some((n, scope)) = self.layout.profile_naming.borrow_mut().take() else {
            return;
        };
        let v = v.trim();
        if v.is_empty() {
            return;
        }
        let op = match n {
            order::Named::New(template) => ProfileOp::new_now(scope, v, template),
            order::Named::Rename(id) => ProfileOp::Rename {
                scope,
                id,
                name: v.to_string(),
            },
        };
        let made = matches!(op, ProfileOp::New { .. });
        if let Some(done) = self.layout_profile_op(op)
            && made
        {
            self.order_profile_made(done.id);
        }
        self.layout_profiles_redraw();
    }

    /// "Delete" of a global profile: the question says who goes back to the global setting.
    pub(super) fn layout_profile_delete_ask(self: &Rc<Live>, id: &str) {
        let scope = self.layout_profiles_scope();
        self.layout_profile_delete_ask_in(scope, id);
    }

    /// The same, for a profile that lives in `scope` (see [`Self::layout_profile_name_in`]).
    fn layout_profile_delete_ask_in(self: &Rc<Live>, scope: layout::Scope, id: &str) {
        let game = Self::scope_key(&scope);
        let (name, note) = {
            let l = self.lays_now();
            (
                profile_rows::name_of(&l, game.as_deref(), &Self::profile_ref(&scope, id)),
                profile_rows::delete_note(&l, &scope, id),
            )
        };
        *self.layout.profile_deleting.borrow_mut() = Some((scope, id.to_owned(), note.clone()));
        self.ask(
            "profile-delete",
            &format!("Delete {name}?"),
            &note,
            &["Delete", "Keep"],
        );
    }

    /// "Delete" of "profile-delete" answered.
    pub(super) fn layout_profile_delete_yes(self: &Rc<Live>) {
        let Some((scope, id, note)) = self.layout.profile_deleting.borrow_mut().take() else {
            return;
        };
        let op = ProfileOp::Delete { scope, id };
        if self.layout_profile_op(op).is_some() {
            self.toast(&note);
        }
        self.layout_profiles_redraw();
    }

    /// The editor pages open on a profile: Settings' for a global one (the Default when `profile.id` is none), the
    /// game's page for a game's.
    pub(super) fn layout_profile_open(self: &Rc<Live>, profile: ProfileRef) {
        self.layout.reset_scope();
        self.layout.page.set(Page::Buttons);
        self.layout.settings_player.set(0);
        match &profile.scope {
            layout::Scope::Global => {
                // the same editor as a game's, with no game: params "layout:"
                *self.layout.game.borrow_mut() = None;
                self.layout_reload();
                *self.layout.profile.borrow_mut() = Some(profile);
                self.go("properties", "layout:", "");
                self.layout_after_open();
            }
            layout::Scope::Game { key: stable, .. } => {
                // the game page of the editor knows its game
                let Some(game) = self.game_of(stable) else {
                    self.refuse("This game has no layout.");
                    return;
                };
                let params = format!("layout:{}", game.key);
                // the in-game overlay does not know the name
                let scope = layout::Scope::Game {
                    key: game.stable.clone(),
                    name: game.name.clone(),
                };
                *self.layout.game.borrow_mut() = Some(game);
                self.layout_reload();
                *self.layout.profile.borrow_mut() = Some(ProfileRef { scope, ..profile });
                self.go("properties", &params, "");
                self.layout_after_open();
            }
        }
    }

    /// The editor is on top: `go` drew it before the place was pushed (it was not a layout place yet), so it is drawn again.
    fn layout_after_open(&self) {
        self.under_bind();
        if self.layout_game_page() {
            self.layout_show();
        }
        self.layout_env_later();
    }

    // ---- the "Controller layouts" form

    /// Is the "Controller layouts" form on top?
    pub(super) fn layout_profiles_here(&self) -> bool {
        profiles_form_here(
            &self.top().route,
            self.layout.opening.get(),
            self.form_now().0,
        )
    }

    /// The scope the form edits: its game's, or the global one.
    pub(super) fn layout_profiles_scope(&self) -> layout::Scope {
        match self.layout.profiles_for.borrow().as_ref() {
            Some(g) if self.layout_profiles_here() => layout::Scope::Game {
                key: g.stable.clone(),
                name: g.name.clone(),
            },
            _ => layout::Scope::Global,
        }
    }

    /// The key of the form's game in the layouts file, if it is one.
    fn layout_profiles_key(&self) -> Option<String> {
        match self.layout_profiles_scope() {
            layout::Scope::Game { key, .. } => Some(key),
            layout::Scope::Global => None,
        }
    }

    /// The key of the game a scope belongs to, if it is a game's.
    fn scope_key(scope: &layout::Scope) -> Option<String> {
        match scope {
            layout::Scope::Game { key, .. } => Some(key.clone()),
            layout::Scope::Global => None,
        }
    }

    /// What a profile id of `scope` is as a slot reference.
    fn profile_ref(scope: &layout::Scope, id: &str) -> layout::SlotRef {
        match scope {
            layout::Scope::Global => layout::SlotRef::Global(id.to_owned()),
            layout::Scope::Game { .. } => layout::SlotRef::Game(id.to_owned()),
        }
    }

    /// The button of the Controllers list that opens the "Controller layouts" form.
    pub(super) fn layouts_open_row(&self) -> Value {
        self.row(
            "controller-layouts",
            "button",
            "Controller layouts",
            &[
                ("text", s("Open")),
                ("opens", s("rows")),
                (
                    "help",
                    s("Layout profiles: what each player's buttons and sticks do."),
                ),
            ],
        )
    }

    /// The "Controller layouts" form is for all games from here on.
    pub(super) fn layout_profiles_global(&self) {
        *self.layout.profiles_for.borrow_mut() = None;
    }

    /// "Controller layout" of the guide: the global profiles.
    pub(super) fn layout_profiles_open_global(self: &Rc<Live>) {
        self.layout_profiles_global();
        self.layout_profiles_go();
    }

    /// "Controller layout..." of a game's menu: the profiles of one game.
    pub(super) fn layout_profiles_open_game(self: &Rc<Live>, key: &str) {
        let Some(stable) = self.stable_of(key) else {
            self.refuse("This game has no layout.");
            return;
        };
        self.accept();
        self.close_layers();
        *self.layout.profiles_for.borrow_mut() = Some(GameRef {
            key: key.to_owned(),
            stable,
            name: self.name_of(key),
        });
        self.layout_profiles_go();
    }

    /// Opens the "Controller layouts" form on top of where the user is (`go` sets `opening` while it draws the form, so the
    /// scope knows the form is already here).
    fn layout_profiles_go(self: &Rc<Live>) {
        self.go("settings", "controller-layouts", "");
        self.under_bind();
    }

    /// The controller each player has, by the order of those that are on for games (which one a picture shows).
    pub(super) fn slot_models(&self) -> Vec<&'static str> {
        let env = self.pads.env.borrow();
        env.iter()
            .flat_map(|e| e.pads.iter())
            .filter(|p| p.on)
            .map(|p| p.model())
            .collect()
    }

    /// The form again, after a change.
    pub(super) fn layout_profiles_redraw(&self) {
        if self.layout_profiles_here() {
            self.show_form();
        }
    }

    /// What each choice row of the form offers: (id, label, detail) per choice.
    fn layout_profiles_choices(&self, id: &str) -> Vec<(String, String, String)> {
        let l = self.lays_now();
        let game = self.layout_profiles_key();
        let of = |r: lco_desktop::pad_page::Row| (r.id, r.label, r.detail);
        if let Some(slot) = id.strip_prefix("lp-slot:").and_then(|n| n.parse().ok()) {
            profile_rows::profile_rows(&l, game.as_deref(), slot)
                .into_iter()
                .filter(|r| r.id.starts_with("profile:"))
                .map(of)
                .collect()
        } else if id == "lp-new" {
            profile_rows::template_rows(&l)
                .into_iter()
                .map(of)
                .collect()
        } else if id == "lp:default" {
            let mut v = vec![("edit".into(), "Edit".into(), String::new())];
            if l.global.default.is_some() {
                v.push(("reset".into(), "Reset to stock".into(), String::new()));
            }
            v
        } else {
            ["edit", "rename", "delete"]
                .iter()
                .map(|a| {
                    (
                        (*a).to_owned(),
                        a[..1].to_uppercase() + &a[1..],
                        String::new(),
                    )
                })
                .collect()
        }
    }

    /// The rows of the "Controller layouts" form: what each player slot uses, whether the game only knows Xbox
    /// controllers, a way to make a profile, and the profiles themselves.
    pub(super) fn layout_profiles_rows(&self) -> Vec<Value> {
        self.pads_refresh();
        let models = self.slot_models();
        let game = self.layout_profiles_key();
        let l = self.lays_now();
        let mut out = vec![];
        let table = if game.as_deref().is_some_and(lco_core::apps::is_key) {
            "Each player's layout in this app. The global setting follows what you chose for all games."
        } else if game.is_some() {
            "Each player's layout in this game. The global setting follows what you chose for all games."
        } else {
            "Each player's layout, by the order of the controllers. Games use it unless they pick their own."
        };
        for slot in 0..4u32 {
            let id = format!("lp-slot:{slot}");
            let picks = self.layout_profiles_choices(&id);
            let rows = profile_rows::profile_rows(&l, game.as_deref(), slot);
            let at = rows
                .iter()
                .filter(|r| r.id.starts_with("profile:"))
                .position(|r| r.checked)
                .map_or(-1.0, |i| i as f64);
            let ch: Vec<(&str, &str, &str)> = picks
                .iter()
                .map(|c| (c.0.as_str(), c.1.as_str(), c.2.as_str()))
                .collect();
            out.push(self.row(
                &id,
                "choice",
                &format!("Player {}", slot + 1),
                &[
                    ("choices", self.choices_d(&ch)),
                    ("selected", n(at)),
                    ("help", s(table)),
                    // the player's controller, for a picture of it (theme API 1.44)
                    (
                        "pad-model",
                        s(models.get(slot as usize).copied().unwrap_or("")),
                    ),
                ],
            ));
        }
        if let Some(game) = game.as_ref().filter(|key| !lco_core::apps::is_key(key)) {
            let env = self.pads.env.borrow();
            let is_on = l.is_playstation_as_xbox(game);
            out.push(self.spec_row(&pads::as_xbox_row(env.as_ref(), is_on)));
        }
        let new = self.layout_profiles_choices("lp-new");
        let ch: Vec<(&str, &str, &str)> = new
            .iter()
            .map(|c| (c.0.as_str(), c.1.as_str(), c.2.as_str()))
            .collect();
        out.push(self.row(
            "lp-new",
            "choice",
            "New profile",
            &[
                ("choices", self.choices_d(&ch)),
                (
                    "help",
                    s("Pick what the new profile starts from, then name it."),
                ),
            ],
        ));
        let mut profiles: Vec<(String, String)> = vec![("lp:default".into(), "Default".into())];
        profiles.extend(
            profile_rows::profile_rows(&l, game.as_deref(), 0)
                .into_iter()
                .filter_map(|r| {
                    let id = r.id.strip_prefix("profile:")?;
                    (id.starts_with("g:") || id.starts_with("p:"))
                        .then(|| (format!("lp:{id}"), r.label))
                }),
        );
        for (id, label) in profiles {
            let acts = self.layout_profiles_choices(if id == "lp:default" {
                "lp:default"
            } else {
                "lp:x"
            });
            let ch: Vec<(&str, &str, &str)> = acts
                .iter()
                .map(|c| (c.0.as_str(), c.1.as_str(), c.2.as_str()))
                .collect();
            let help = if id == "lp:default" {
                "The layout every game starts with. Edit it, or put it back to stock."
            } else if id.starts_with("lp:g:") {
                "A profile for any game. Edit, rename or delete it."
            } else {
                "A profile of this game only. Edit, rename or delete it."
            };
            out.push(self.row(
                &id,
                "choice",
                &label,
                &[("choices", self.choices_d(&ch)), ("help", s(help))],
            ));
        }
        out
    }

    /// The switch of a game's "Controller layouts" form; false when it is another one.
    pub(super) fn layout_profiles_flag(self: &Rc<Live>, id: &str, on: bool) -> bool {
        let layout::Scope::Game { key: game, name } = self.layout_profiles_scope() else {
            return false;
        };
        if id != pads::AS_XBOX {
            return false;
        }
        self.layout_profile_op(ProfileOp::PlaystationAsXbox { game, name, on });
        self.layout_profiles_redraw();
        true
    }

    /// A choice made on the "Controller layouts" form; false when the form is not on top.
    pub(super) fn layout_profiles_choose(self: &Rc<Live>, id: &str, i: usize) -> bool {
        if !self.layout_profiles_here() {
            return false;
        }
        let Some((c, ..)) = self.layout_profiles_choices(id).into_iter().nth(i) else {
            return true;
        };
        let (scope, game) = (self.layout_profiles_scope(), self.layout_profiles_key());
        if let Some(slot) = id.strip_prefix("lp-slot:").and_then(|n| n.parse().ok()) {
            let op = match profile_rows::parse_pick(&c) {
                Some(profile_rows::Pick::Inherit) => {
                    game.map(|game| ProfileOp::SlotClear { game, slot })
                }
                Some(profile_rows::Pick::Slot(to)) => Some(ProfileOp::SlotSet { scope, slot, to }),
                None => None,
            };
            if let Some(op) = op {
                self.layout_profile_op(op);
            }
            self.layout_profiles_redraw();
        } else if id == "lp-new" {
            if let Some(t) = profile_rows::parse_template(&c) {
                self.layout_profile_name_in(order::Named::New(Some(t)), scope);
            }
        } else if let Some(rest) = id.strip_prefix("lp:") {
            // a game's form lists the global profiles too: "g:" ones live in the global table, "p:" ones in the
            // game's, and the Default profile is always the global one
            let (scope, pid) = match rest.split_once(':') {
                Some(("g", p)) => (layout::Scope::Global, Some(p.to_owned())),
                Some((_, p)) => (scope, Some(p.to_owned())),
                None => (layout::Scope::Global, None),
            };
            match (c.as_str(), pid) {
                ("edit", pid) => self.layout_profile_open(ProfileRef { scope, id: pid }),
                ("rename", Some(pid)) => {
                    self.layout_profile_name_in(order::Named::Rename(pid), scope)
                }
                ("delete", Some(pid)) => self.layout_profile_delete_ask_in(scope, &pid),
                ("reset", None) => self.ask(
                    "profile-reset",
                    "Reset the Default profile?",
                    "It goes back to the stock layout.",
                    &["Reset", "Keep"],
                ),
                _ => {}
            }
        }
        true
    }

    /// "Reset" of "profile-reset" answered.
    pub(super) fn layout_profile_reset_yes(self: &Rc<Live>) {
        self.layout_profile_op(ProfileOp::DefaultReset);
        self.layout_profiles_redraw();
    }

    // ---- the changes

    /// A change by the person: in the cached layouts at once, in the file by the writer thread.
    fn layout_edit(self: &Rc<Live>, what: What) {
        if self.lays_now().read_only {
            self.refuse("The layouts file is from a newer version.");
            return;
        }
        let combo = self.shared.combo();
        // another layout altogether: the set, layer and menu were the old one's
        let afresh = matches!(what, What::Reset | What::Own(_) | What::Copy);
        let ed = self.layout_ctx(|c| c.ed(what));
        let warnings = {
            let mut l = self.layout.lays.borrow_mut();
            ed.apply(l.get_or_insert_with(Layouts::load), &combo)
        };
        if let Some(w) = warnings.first() {
            self.toast(w);
        }
        if afresh {
            self.layout.reset_scope();
        } else {
            self.layout_ctx(|c| self.layout.clamp_scope(&c.full().0));
        }
        if !self.trial {
            self.layout.pending.set(self.layout.pending.get() + 1);
            let _ = writer_of(&self.layout.writer).send((Write::Ed(ed), combo));
        }
        self.layout_redraw();
    }

    fn layout_written(self: &Rc<Live>, ok: bool) {
        let left = self.layout.pending.get().saturating_sub(1);
        self.layout.pending.set(left);
        if !ok {
            self.refuse("The layout could not be saved.");
            self.layout.stale.set(true);
        }
        // the cache is read again once every write is done: what the file has, a failed write left out
        if left == 0 && self.layout.stale.get() {
            self.layout_reload();
            self.layout_ctx(|c| self.layout.clamp_scope(&c.full().0));
            self.layout_redraw();
        }
    }

    fn layout_cur(&self) -> PlayerLayout {
        self.layout_ctx(|c| c.cur().0)
    }

    pub(super) fn layout_flag(self: &Rc<Live>, id: &str, on: bool) {
        // Own layout off throws the layout away: a question first, unless it holds nothing yet
        if id == "lay:own"
            && !on
            && self.layout_ctx(|c| {
                let (full, own) = c.full();
                own && full != PlayerLayout::default()
            })
        {
            self.layout.own_off.set(true);
            let app = self.layout_ctx(|c| match c.who().0 {
                model::Slot::Game { id, .. } => lco_desktop::layout::shipped(&id).is_some(),
                _ => false,
            });
            self.ask(
                "layout-reset",
                "Turn off the own layout?",
                if app {
                    "Every change on these pages is lost. The app takes the layout it comes with."
                } else {
                    "Every change on these pages is lost. The game takes the shared layout."
                },
                &["Turn off", "Keep"],
            );
            return;
        }
        if let Some(w) = self
            .layout
            .menu
            .get()
            .and_then(|m| menus::menu_flag(id, on, m))
            .or_else(|| what_flag(id, on))
        {
            self.layout_edit(w);
        }
    }

    pub(super) fn layout_choose(self: &Rc<Live>, id: &str, i: usize) {
        let Some(c) = self
            .layout_now()
            .into_iter()
            .find(|r| r.id == id)
            .and_then(|r| r.choices.get(i).map(|c| c.0.clone()))
        else {
            return;
        };
        let note = self
            .layout_now()
            .into_iter()
            .find(|r| r.id == id)
            .and_then(|r| r.notes.get(i).cloned())
            .unwrap_or_default();
        if !note.is_empty() {
            self.refuse(&note);
            return;
        }
        if id == "lay:set" {
            self.layout.set.set(c.parse().unwrap_or(0));
            self.layout.layer.set(None);
            self.layout_redraw();
            return;
        }
        if id == "lay:layer" {
            self.layout.layer.set(c.parse().ok());
            self.layout_redraw();
            return;
        }
        if id.starts_with("vm:")
            && let Some(m) = self.layout.menu.get()
        {
            if let Some(w) = menus::menu_choose(id, &c, m) {
                self.layout_edit(w);
            }
            return;
        }
        if id == "lay:player" {
            let at = c.parse().unwrap_or(0);
            if self.layout_game_page() {
                self.layout.player.set(at);
            } else {
                self.layout.settings_player.set(at);
            }
            self.layout.reset_scope();
            self.layout_redraw();
            return;
        }
        if let Some(w) = what_choose(id, &c, &self.layout_cur()) {
            self.layout_edit_new(w);
        }
    }

    /// A choice of a row made by its id (the picker sends ids, not places). An id the list lacks is still
    /// applied on a button or menu row when it is a key, a mouse button or a chord the picker built.
    pub(super) fn layout_choose_id(self: &Rc<Live>, id: &str, choice: &str) {
        let Some(row) = self.layout_now().into_iter().find(|r| r.id == id) else {
            return;
        };
        if let Some(i) = row.choices.iter().position(|c| c.0 == choice) {
            self.layout_choose(id, i);
            return;
        }
        let keys_only = matches!(
            parse_target(choice),
            Some(Some(Target::Key(_) | Target::Mouse(_) | Target::Chord(_)))
        );
        if !keys_only || !(id.starts_with("lay:b:") || id.starts_with("vm:e:")) {
            self.refuse("Not a key or button here");
            return;
        }
        if let Some(m) = self.layout.menu.get().filter(|_| id.starts_with("vm:")) {
            if let Some(w) = menus::menu_choose(id, choice, m) {
                self.layout_edit(w);
            }
        } else if let Some(w) = what_choose(id, choice, &self.layout_cur()) {
            self.layout_edit_new(w);
        }
    }

    /// A key or mouse button added to or taken out of what a button presses, by the picker's "together" mode.
    pub(super) fn layout_toggle_id(self: &Rc<Live>, id: &str, choice: &str) {
        let member = match parse_target(choice) {
            Some(Some(t @ (Target::Key(_) | Target::Mouse(_)))) => t,
            _ => {
                self.refuse("Only keys and mouse buttons go together");
                return;
            }
        };
        if let Some(n) = id.strip_prefix("lay:b:") {
            let Some(from) = btn_by_name(n) else { return };
            let now = self
                .layout_cur()
                .buttons
                .iter()
                .find(|r| r.from == from)
                .map(|r| r.to.clone());
            match toggled(&now, member) {
                Ok(t) => {
                    if let Some(w) = what_choose(id, &target_id(&t), &self.layout_cur()) {
                        self.layout_edit_new(w);
                        self.sound("list-click");
                    }
                }
                Err(e) => self.refuse(e),
            }
        } else if id.starts_with("vm:e:")
            && let Some(m) = self.layout.menu.get()
        {
            // the keys of a menu entry are rows of their own, so here a pick only sets the key of the row
            if let Some(w) = menus::menu_choose(id, &target_id(&Some(member)), m) {
                self.layout_edit(w);
                self.sound("list-click");
            }
        }
    }

    /// How many sets, layers (of the set edited) and menus there are.
    fn layout_counts(&self) -> (usize, usize, usize) {
        let full = self.layout_ctx(|c| c.full().0);
        let set = self.layout.set.get().min(full.sets.len());
        (
            full.sets.len(),
            layers_of(&full, set).len(),
            full.menus.len(),
        )
    }

    /// A change that may make a set, a layer or a menu: the page then edits the new set or layer, or opens
    /// the new menu (when it is on the Virtual menus page).
    fn layout_edit_new(self: &Rc<Live>, what: What) {
        let (s0, l0, m0) = self.layout_counts();
        self.layout_edit(what);
        let (s1, l1, m1) = self.layout_counts();
        if s1 > s0 {
            self.layout.set.set(s1);
            self.layout.layer.set(None);
        } else if l1 > l0 {
            self.layout.layer.set(Some(l1 - 1));
        }
        if m1 > m0 && self.layout_page_now() == Page::Menus {
            self.layout.menu.set(Some(m1 - 1));
        }
        self.layout_redraw();
    }

    /// A slider stepped: true when the row is one.
    pub(super) fn layout_step(self: &Rc<Live>, id: &str, d: f64) -> bool {
        if menus::is_menu_slider(id) {
            let full = self.layout_ctx(|c| c.full().0);
            if let Some(w) = self
                .layout
                .menu
                .get()
                .and_then(|m| menus::menu_step(id, d, m, &full))
            {
                self.sound("list-click");
                self.layout_edit(w);
            }
            return true;
        }
        let cur = self.layout_cur();
        if slider_spec(id, &cur).is_none() {
            // a button's list holds "new set", "new layer" and the like: left and right would make them
            return id.starts_with("lay:b:") || id.starts_with("vm:e:");
        }
        if let Some(w) = what_step(id, d, &cur) {
            self.sound("list-click");
            self.layout_edit(w);
        }
        true
    }

    pub(super) fn layout_press(self: &Rc<Live>, id: &str) {
        // the gear's "Does nothing" and "Reset to default" (`FormRow.actions`): as the choice of the "none" place and the X of the row were
        if let Some((row, none)) = rows::gear_split(id)
            && let Some(r) = self.layout_now().into_iter().find(|r| r.id == row)
        {
            if !none {
                self.layout_reset_row(row);
            } else if let Some(at) = r.choices.iter().position(|c| c.0 == "none") {
                self.layout_choose(row, at);
            }
            return;
        }
        if self.layout_read_only() && edits_a_part(id) {
            self.refuse("Turn on Own layout first.");
            return;
        }
        match id {
            "lay:copy" => self.layout_edit(What::Copy),
            "lay:reset" => {
                self.layout.own_off.set(false);
                self.ask(
                    "layout-reset",
                    "Reset this layout?",
                    "Every change on these pages is lost.",
                    &["Reset", "Keep"],
                )
            }
            "lay:set:new" => self.layout_edit_new(What::New(Made::Set, None)),
            "lay:layer:new" => self.layout_edit_new(What::New(Made::Layer(LayerMode::Hold), None)),
            "lay:set:rename" | "lay:set:delete" if self.layout.set.get() == 0 => {
                self.refuse("The default set cannot be renamed or deleted.");
            }
            "lay:layer:rename" | "lay:layer:delete" if self.layout.layer.get().is_none() => {
                self.refuse("Pick a layer first.");
            }
            "lay:set:rename" | "lay:layer:rename" | "vm:name" => {
                let part = match id {
                    "lay:set:rename" => Part::Set,
                    "lay:layer:rename" => Part::Layer,
                    _ => match self.layout.menu.get() {
                        Some(m) => Part::Menu(m),
                        None => return,
                    },
                };
                let now = self.layout_part_name(part);
                *self.layout.naming.borrow_mut() = Some(Naming::Part(part));
                self.ask_text(&(
                    "lay-name".into(),
                    "Name".into(),
                    "Up to 24 characters.".into(),
                    now,
                ));
            }
            "lay:set:delete" | "lay:layer:delete" | "vm:delete" => {
                let (part, what) = match id {
                    "lay:set:delete" => (Part::Set, "this set"),
                    "lay:layer:delete" => (Part::Layer, "this layer"),
                    _ => match self.layout.menu.get() {
                        Some(m) => (Part::Menu(m), "this virtual menu"),
                        None => return,
                    },
                };
                *self.layout.deleting.borrow_mut() = Some(part);
                self.ask(
                    "layout-delete",
                    &format!("Delete {what}?"),
                    "What it holds is lost. Buttons that point at it do nothing.",
                    &["Delete", "Keep"],
                );
            }
            "vm:back" => {
                self.layout.menu.set(None);
                self.layout_redraw();
            }
            _ => {
                let m = self.layout.menu.get();
                if let Some(i) = id.strip_prefix("vm:open:") {
                    self.layout.menu.set(i.parse().ok());
                    self.layout_redraw();
                } else if let Some(w) = menus::menu_press(id, m) {
                    self.layout_edit_new(w);
                } else if let Some(m) = m
                    && let Some(k) = id
                        .strip_prefix("vm:e:")
                        .and_then(|r| r.strip_suffix(":label"))
                        .and_then(|k| k.parse::<usize>().ok())
                {
                    let now = self
                        .layout_ctx(|c| c.full().0)
                        .menus
                        .get(m)
                        .and_then(|v| v.entries.get(k))
                        .map(|e| e.label.clone())
                        .unwrap_or_default();
                    *self.layout.naming.borrow_mut() = Some(Naming::Label(m, k));
                    self.ask_text(&(
                        "lay-label".into(),
                        "Label".into(),
                        "Up to 16 characters. The text on the slice.".into(),
                        now,
                    ));
                }
            }
        }
    }

    /// The name of the set, layer or menu edited now.
    fn layout_part_name(&self, part: Part) -> String {
        let full = self.layout_ctx(|c| c.full().0);
        let (set, layer) = self.layout_ctx(|c| c.scope(&full));
        match part {
            Part::Set => set
                .checked_sub(1)
                .and_then(|k| full.sets.get(k))
                .map(|x| x.name.clone()),
            Part::Layer => layer.and_then(|k| layers_of(&full, set).get(k).map(|x| x.name.clone())),
            Part::Menu(i) => full.menus.get(i).map(|x| x.name.clone()),
        }
        .unwrap_or_default()
    }

    /// The text entry of "lay-name" was committed.
    pub(super) fn layout_named(self: &Rc<Live>, v: &str) {
        self.sound("accept-layer");
        self.close_layer();
        let Some(n) = self.layout.naming.borrow_mut().take() else {
            return;
        };
        let v = v.trim();
        if v.is_empty() {
            return;
        }
        self.layout_edit(match n {
            Naming::Part(p) => What::Rename(p, v.to_string()),
            Naming::Label(m, k) => What::Menu(m, M::Label(k, v.to_string())),
        });
    }

    /// "Delete" answered.
    pub(super) fn layout_delete_yes(self: &Rc<Live>) {
        let Some(p) = self.layout.deleting.borrow_mut().take() else {
            return;
        };
        let before = self.layout_counts();
        self.layout_edit(What::Delete(p));
        // nothing went (a shared layout): the place is kept
        if self.layout_counts() == before {
            return;
        }
        match p {
            Part::Set => {
                self.layout.set.set(0);
                self.layout.layer.set(None);
            }
            Part::Layer => self.layout.layer.set(None),
            Part::Menu(_) => self.layout.menu.set(None),
        }
        self.layout_redraw();
    }

    /// X on a row.
    pub(super) fn layout_reset_row(self: &Rc<Live>, id: &str) {
        let inherit = self.layout_ctx(|c| c.scope(&c.full().0)) != (0, None);
        if let Some(w) = what_default_in(id, inherit) {
            self.layout_edit(w);
        }
    }

    /// "Reset" answered.
    pub(super) fn layout_reset_yes(self: &Rc<Live>) {
        let w = if self.layout.own_off.replace(false) {
            What::Own(false)
        } else {
            What::Reset
        };
        self.layout_edit(w);
    }

    /// The summary of a page of the Settings group that holds them.
    pub(super) fn layout_summary(&self, id: &str) -> String {
        match id.strip_prefix("controllers-").and_then(Page::from_id) {
            Some(Page::Layout) => "Who the layout is for",
            Some(Page::Buttons) => "Remap the face, bumper and menu buttons",
            Some(Page::Dpad) => "Remap the directional pad",
            Some(Page::Triggers) => "Remap the triggers",
            Some(Page::Sticks) => "Sticks as keys or mouse",
            Some(Page::Gyro) => "Aim with the gyro",
            Some(Page::Menus) => "Rings of choices that a button opens",
            None => "",
        }
        .into()
    }
}

/// The parts of the controller a layout row is about, for a theme that lights them in its picture (`FormRow.pad-lit`,
/// theme API 1.44): the bits of `PadTest.buttons`, then the left trigger 15 and the right trigger 16.
pub(super) fn row_lit(id: &str) -> i32 {
    const PARTS: [&str; 17] = [
        "a", "b", "x", "y", "lb", "rb", "start", "select", "up", "down", "left", "right", "ls",
        "rs", "guide", "lt", "rt",
    ];
    let part = match id.strip_prefix("lay:b:") {
        Some("back") => "select",
        Some(b) => b,
        None if id.starts_with("lay:ls:") => "ls",
        None if id.starts_with("lay:rs:") => "rs",
        None => return 0,
    };
    PARTS.iter().position(|p| *p == part).map_or(0, |i| 1 << i)
}

/// The sign a theme draws before a layout row (`FormRow.glyph`, theme API 1.14): the disc of the pad button the row
/// maps, "pad" for a stick row and the player row, "motion" for a gyro row, "" for none. The d-pad's four rows share
/// one disc, and Select is the Back button.
pub(super) fn row_glyph(id: &str) -> &'static str {
    if let Some(b) = id.strip_prefix("lay:b:") {
        return match b {
            "up" | "down" | "left" | "right" => "dpad",
            "select" | "back" => "back",
            "a" => "a",
            "b" => "b",
            "x" => "x",
            "y" => "y",
            "lb" => "lb",
            "rb" => "rb",
            "lt" => "lt",
            "rt" => "rt",
            "start" => "start",
            "ls" => "ls",
            "rs" => "rs",
            _ => "",
        };
    }
    if id.starts_with("lay:ls:") || id.starts_with("lay:rs:") || id == "lay:player" {
        "pad"
    } else if id.starts_with("lay:g:") {
        "motion"
    } else {
        ""
    }
}
