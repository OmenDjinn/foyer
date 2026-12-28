//! Putting controller layouts on the pads: which layout is wanted now (the game in front, the pad, its
//! slot) against which InputPlumber profile each pad has, and the loads that close the gap.
//!
//! [`reconcile`] is idempotent and cheap (one `ProfileName` read per pad plus, when a layout is wanted,
//! one read of all pads' target types), so every
//! hook just calls it: a game starting or ending, focus changing between a game and the console, the
//! overlay opening and closing, a pad switched on, and [`crate::inputplumber::keep`] after every
//! InputPlumber signal (that is what puts a layout back after an InputPlumber restart or a replug: a
//! fresh composite has the stock profile "Default").
//!
//! What is wanted ([`Active`]): the layout of the game that owns [`ACTIVE`] while a game is in front and
//! the overlay is closed, nothing otherwise (then a profile of ours, `lco-...`, is swapped for the
//! neutral one so the console and the overlay see the pad unmapped). A pad is only touched when a layout
//! is wanted for it or it carries a profile of ours: with no layouts anywhere InputPlumber's stock
//! profile is never replaced.

use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

use lco_core::pad_combo::PadButton;

use crate::inputplumber::Plumber;
use crate::layout::{Layouts, PlayerLayout, StickCals, Target};
use crate::layout_profile::{
    Caps, Generated, LcoFeatures, NEUTRAL_NAME, generate_calibrated, neutral,
};

/// Prefix of the names of the profiles this module loads.
pub const OURS: &str = "lco-";

/// What is on screen / running, as far as layouts care.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Active {
    /// `GameKey::stable_id()` of the game that owns the pads (the latest started one), if any.
    pub game: Option<String>,
    /// The console (not a game) is in front: pads stay unmapped.
    pub ui_front: bool,
    /// The in-game overlay is open: pads stay unmapped so it sees them as they are.
    pub overlay_open: bool,
}

impl Default for Active {
    /// The console just started: it is in front, no game.
    fn default() -> Self {
        Active {
            game: None,
            ui_front: true,
            overlay_open: false,
        }
    }
}

impl Active {
    /// The game whose layout is wanted now: the owning game while it is in front and the overlay is closed.
    pub fn wanted_game(&self) -> Option<&str> {
        if self.ui_front || self.overlay_open {
            None
        } else {
            self.game.as_deref()
        }
    }
}

/// Shared state the console's hooks write and `keep()` reads.
pub static ACTIVE: Mutex<Active> = Mutex::new(Active {
    game: None,
    ui_front: true,
    overlay_open: false,
});

fn active_lock() -> std::sync::MutexGuard<'static, Active> {
    ACTIVE.lock().unwrap_or_else(|e| e.into_inner())
}

/// A copy of [`ACTIVE`].
pub fn active() -> Active {
    active_lock().clone()
}

/// Sets the game that owns the pads (`None`: none).
pub fn set_game(game: Option<String>) {
    let mut a = active_lock();
    if a.game != game {
        crate::layout_sets::reset_all();
    }
    a.game = game;
}

/// What the game list changing means for [`Active::game`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Nothing changes.
    Nothing,
    /// This game owns the pads now.
    Set(String),
    /// No game owns the pads.
    Clear,
}

/// Game start/end bookkeeping. `was_running` and `now_running` are the stable ids of the running games,
/// oldest start first. The latest started game owns the pads; when the owner ends, the latest of the
/// games still running does, else none.
pub fn plan(was_running: &[String], now_running: &[String], active: &Active) -> Action {
    let started = now_running.iter().rev().find(|g| !was_running.contains(g));
    if let Some(g) = started {
        return if active.game.as_deref() == Some(g.as_str()) {
            Action::Nothing
        } else {
            Action::Set(g.clone())
        };
    }
    match &active.game {
        Some(owner) if !now_running.contains(owner) => match now_running.last() {
            Some(g) => Action::Set(g.clone()),
            None => Action::Clear,
        },
        _ => Action::Nothing,
    }
}

/// Applies an [`Action`] to [`ACTIVE`]; true when the owner changed.
pub fn apply_action(a: &Action) -> bool {
    let mut act = active_lock();
    let changed = match a {
        Action::Nothing => false,
        Action::Set(g) => {
            let changed = act.game.as_deref() != Some(g.as_str());
            act.game = Some(g.clone());
            changed
        }
        Action::Clear => act.game.take().is_some(),
    };
    if changed {
        // a game starts or ends: every pad is back on the base set
        crate::layout_sets::reset_all();
    }
    changed
}

/// What one [`reconcile`] pass did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Report {
    /// InputPlumber is not running or has no pads: nothing to do, nothing to show.
    IpOff,
    /// The pass ran.
    Ran(Outcome),
}

/// The details of a pass that ran. Pads are named by their key.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Outcome {
    /// Pads that got their layout's profile.
    pub loaded: Vec<String>,
    /// Pads that got the neutral profile back.
    pub reverted: Vec<String>,
    /// Pads left alone (nothing wanted, or already right).
    pub unchanged: usize,
    /// Pads whose load waits because a combo button is held.
    pub delayed: Vec<String>,
    /// Pads with a saved dead zone whose gamepad target is not known yet; they keep their profile and a
    /// later pass asks again.
    pub deferred: Vec<String>,
    /// Per-pad failures ("pad key: error"), for the log; the next pass tries again.
    pub errors: Vec<String>,
    /// Pads whose layout is not the one the last pass generated for them: their action set goes back to
    /// the base ([`crate::layout_sets::reset_pad`]).
    pub reset_sets: Vec<String>,
}

impl Report {
    /// Something is left to do that a later pass may manage (combo button held, dead-zone probe unanswered, failed load, vanished pad).
    pub fn retry(&self) -> bool {
        match self {
            Report::IpOff => false,
            Report::Ran(o) => {
                !o.delayed.is_empty() || !o.deferred.is_empty() || !o.errors.is_empty()
            }
        }
    }

    /// True when a pad's profile changed.
    pub fn changed(&self) -> bool {
        match self {
            Report::IpOff => false,
            Report::Ran(o) => !o.loaded.is_empty() || !o.reverted.is_empty(),
        }
    }

    /// The failures worth a toast "Layout not applied": none while only waiting or IP is off.
    pub fn failed(&self) -> bool {
        matches!(self, Report::Ran(o) if !o.errors.is_empty())
    }

    /// Writes what happened to the log (quietly when nothing did).
    pub fn log(&self) {
        let Report::Ran(o) = self else { return };
        if !o.loaded.is_empty() || !o.reverted.is_empty() {
            tracing::info!(
                "layouts: loaded {:?}, back to neutral {:?}",
                o.loaded,
                o.reverted
            );
        }
        if !o.delayed.is_empty() {
            tracing::info!(
                "layouts: waiting for the combo to be let go: {:?}",
                o.delayed
            );
        }
        if !o.deferred.is_empty() {
            tracing::info!(
                "layouts: dead zone waits for the pad's gamepad target: {:?}",
                o.deferred
            );
        }
        for e in &o.errors {
            tracing::warn!("layouts: not applied: {e}");
        }
    }
}

pub(crate) fn caps_of(types: &[String]) -> Caps {
    Caps {
        has_mouse: types.iter().any(|t| t == "mouse"),
        has_keyboard: types.iter().any(|t| t == "keyboard"),
    }
}

/// Makes every on pad's profile what `active` wants.
///
/// * wanted = the layout `lay` resolves for (game, pad key, slot) when [`Active::wanted_game`] is a game,
///   else nothing;
/// * a pad is touched only when something is wanted for it or its `ProfileName` starts with `lco-`;
/// * a wanted profile whose name differs from the pad's is loaded; no wanted layout on a pad that has an
///   `lco-` profile (not the neutral one) loads the neutral profile;
/// * the slot is the pad's index in `p.state()` (player order);
/// * `held(combo)` true (a button of `combo` is down) delays the load to a later pass: a load releases held
///   buttons and the combo must not be cut short;
/// * a pad with options in `lay.global` ([`crate::layout::PadOpts`]: the Nintendo face swap, stick and
///   trigger calibration) is wanted in every state, game or not: the swap goes into the wanted layout
///   (an empty one when there is none) and the calibration only when `Plumber::supports_devnodes`;
/// * `Caps` come from the pad's live target types, so key and mouse entries are refused on a pad that
///   has no such target.
///
/// Never panics; failures are collected per pad in the [`Report`].
pub fn reconcile(
    p: &dyn Plumber,
    lay: &Layouts,
    active: &Active,
    combo: &[PadButton],
    held: &dyn Fn(&[PadButton]) -> bool,
) -> Report {
    reconcile_with(
        p,
        lay,
        active,
        combo,
        held,
        // the overlay off: menu buttons take nothing from the pad
        &LcoFeatures {
            quiet_menus: !crate::layout_sets::overlay_on(),
            ..crate::inputplumber::features()
        },
        &crate::layout_sets::current_set,
    )
}

/// What the last pass generated for one pad: the profiles of all its sets, kept while nothing they depend
/// on changes, so a set switch loads cached text and a pass with nothing to load generates nothing.
struct Gen {
    layout: PlayerLayout,
    combo: Vec<PadButton>,
    caps: Caps,
    dz: Option<crate::layout::Deadzone>,
    cal: Option<StickCals>,
    feat: LcoFeatures,
    all: Vec<Generated>,
}

/// Pad key -> its last generated profiles.
static GENERATED: Mutex<Vec<(String, Gen)>> = Mutex::new(Vec::new());

/// Most pads kept in [`GENERATED`].
const GEN_PADS: usize = 16;

/// The profiles of every set of `layout` for this pad, from the cache when nothing changed. The second
/// value is true when the pad had profiles before for a different layout (its set goes back to the base).
fn generated_for(
    key: &str,
    layout: &PlayerLayout,
    combo: &[PadButton],
    caps: Caps,
    dz: Option<crate::layout::Deadzone>,
    cal: Option<StickCals>,
    feat: &LcoFeatures,
) -> (Vec<Generated>, bool) {
    let mut cache = GENERATED.lock().unwrap_or_else(|e| e.into_inner());
    let at = cache.iter().position(|(k, _)| k == key);
    if let Some(i) = at {
        let g = &cache[i].1;
        if g.layout == *layout
            && g.combo == combo
            && g.caps == caps
            && g.dz == dz
            && g.cal == cal
            && g.feat == *feat
        {
            return (g.all.clone(), false);
        }
    }
    let all = generate_calibrated(layout, combo, caps, dz.as_ref(), cal.as_ref(), feat);
    let layout_changed = at.is_some_and(|i| cache[i].1.layout != *layout);
    let entry = Gen {
        layout: layout.clone(),
        combo: combo.to_vec(),
        caps,
        dz,
        cal,
        feat: *feat,
        all: all.clone(),
    };
    match at {
        Some(i) => cache[i].1 = entry,
        None => {
            if cache.len() >= GEN_PADS {
                cache.remove(0);
            }
            cache.push((key.to_owned(), entry));
        }
    }
    (all, layout_changed)
}

/// The face swap on the sets and layers as well: [`PlayerLayout::with_face_swap`] does the base, a set's or
/// layer's remap that targets a face button must target the partner too (an identity remap, "plain here",
/// then lands on the partner, which is what the swapped base does for that button).
fn swap_sets(l: &PlayerLayout) -> PlayerLayout {
    use lco_core::pad_combo::PadButton as B;
    fn partner(b: B) -> B {
        match b {
            B::A => B::B,
            B::B => B::A,
            B::X => B::Y,
            B::Y => B::X,
            o => o,
        }
    }
    let swap = |v: &mut Vec<crate::layout::Remap>| {
        for r in v.iter_mut() {
            if let Target::Pad(t) = &r.to {
                r.to = Target::Pad(partner(*t));
            }
        }
    };
    let mut out = l.with_face_swap();
    for l in out.layers.iter_mut() {
        swap(&mut l.buttons);
    }
    for s in out.sets.iter_mut() {
        swap(&mut s.buttons);
        for l in s.layers.iter_mut() {
            swap(&mut l.buttons);
        }
    }
    out
}

/// [`reconcile`] with the InputPlumber features and the pads' action sets given: `sets(pad key)` is the
/// set a pad is on (clamped to the sets its layout has). The features are part of what is wanted: the
/// profile text depends on them, so an InputPlumber that gained them gets a new load.
pub fn reconcile_with(
    p: &dyn Plumber,
    lay: &Layouts,
    active: &Active,
    combo: &[PadButton],
    held: &dyn Fn(&[PadButton]) -> bool,
    feat: &LcoFeatures,
    sets: &dyn Fn(&str) -> usize,
) -> Report {
    let state = match p.state() {
        Ok(s) if !s.pads.is_empty() => s,
        _ => return Report::IpOff,
    };
    let game = active.wanted_game();
    // The live target types of all pads, read once and only when some layout is wanted.
    let mut targets: Option<Result<Vec<(String, Vec<String>)>, String>> = None;
    // whether the patched InputPlumber is there, read once and only when a pad has a calibration
    let mut devnodes: Option<bool> = None; // only a known answer is kept
    let mut out = Outcome::default();
    for (slot, pad) in state.pads.iter().enumerate() {
        if !pad.on {
            continue;
        }
        let cur = match p.profile_name(&pad.path) {
            Ok(n) => n,
            Err(e) => {
                out.errors.push(format!("{}: {e}", pad.key));
                continue;
            }
        };
        // the slot is the pad's index in `state.pads` (the player order), so a profile follows the slot
        let layout = game.and_then(|g| lay.resolve_slot(Some(g), slot as u32, &pad.key));
        let opts = lay.global.opts_for(&pad.key);
        // None: leave alone; Some((generated, is_revert)): load.
        let load = match (layout, opts) {
            (None, None) => {
                (cur.starts_with(OURS) && cur != NEUTRAL_NAME).then(|| (neutral(), true))
            }
            (layout, opts) => {
                let caps = match layout {
                    Some(_) => {
                        let all = targets.get_or_insert_with(|| p.all_target_types());
                        match all {
                            Ok(v) => match v.iter().find(|(path, _)| *path == pad.path) {
                                Some((_, t)) => caps_of(t),
                                None => {
                                    out.errors
                                        .push(format!("{}: that controller is gone", pad.key));
                                    continue;
                                }
                            },
                            Err(e) => {
                                out.errors.push(format!("{}: {e}", pad.key));
                                continue;
                            }
                        }
                    }
                    // nothing but the pad's own options: no key or mouse entries, no need to ask
                    None => Caps::ALL,
                };
                // The pad's options apply in every state: the swap and the calibration are part of the
                // profile even where no game layout is wanted (console in front, overlay open).
                let mut eff = layout.cloned().unwrap_or_default();
                let mut dz = None;
                let mut cal = None;
                if let Some(o) = opts {
                    cal = o.sticks.filter(|_| feat.stick_calibration);
                    if o.nintendo {
                        eff = swap_sets(&eff);
                    }
                    if o.deadzone.is_some() {
                        if devnodes.is_none() {
                            devnodes = p.probe_devnodes();
                        }
                        match devnodes {
                            Some(true) => dz = o.deadzone,
                            Some(false) => {}
                            // not known now (a bus error, a pad just connected): the profile the pad
                            // has stays; a calibrated pad is not flipped to the plain one and back
                            None => {
                                out.deferred.push(pad.key.clone());
                                continue;
                            }
                        }
                    }
                }
                // a pad's own options alone (no game layout) are cached apart from its game layouts, so the
                // console in front does not look like a layout change
                let cache_key = if layout.is_some() {
                    pad.key.clone()
                } else {
                    format!("{}#options", pad.key)
                };
                let (all, layout_changed) =
                    generated_for(&cache_key, &eff, combo, caps, dz, cal, feat);
                // no game layout (neutral wanted): the base set; else the pad's set, if its layout has it
                let want = if layout.is_some() && !layout_changed {
                    sets(&pad.key).min(all.len().saturating_sub(1))
                } else {
                    0
                };
                if layout_changed {
                    out.reset_sets.push(pad.key.clone());
                }
                let g = all.get(want).cloned().unwrap_or_else(neutral);
                if layout.is_none() && g.name == NEUTRAL_NAME {
                    // the options do nothing on this pad right now: as for a pad with none
                    (cur.starts_with(OURS) && cur != NEUTRAL_NAME).then(|| (neutral(), true))
                } else {
                    (g.name != cur).then_some((g, false))
                }
            }
        };
        let Some((g, revert)) = load else {
            out.unchanged += 1;
            continue;
        };
        if !combo.is_empty() && held(combo) {
            out.delayed.push(pad.key.clone());
            continue;
        }
        match p.load_profile(&pad.path, &g.yaml) {
            Ok(()) if revert => out.reverted.push(pad.key.clone()),
            Ok(()) => out.loaded.push(pad.key.clone()),
            Err(e) => out.errors.push(format!("{}: {e}", pad.key)),
        }
    }
    Report::Ran(out)
}

/// The cache of [`current_layouts`]: what the file's (mtime, length) was when it was read.
static CACHE: Mutex<Option<(Option<(SystemTime, u64)>, Layouts)>> = Mutex::new(None);

/// The layouts file as it is now: re-read only when its mtime or length changed since the last call.
pub fn current_layouts() -> Layouts {
    match Layouts::default_path() {
        Some(p) => layouts_at(&p),
        None => Layouts::default(),
    }
}

fn layouts_at(path: &Path) -> Layouts {
    let stamp = std::fs::metadata(path)
        .ok()
        .and_then(|m| Some((m.modified().ok()?, m.len())));
    let mut c = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((s, l)) = c.as_ref()
        && *s == stamp
        && cache_path_matches(path)
    {
        return l.clone();
    }
    let l = Layouts::load_from(path);
    *c = Some((stamp, l.clone()));
    *LAST_PATH.lock().unwrap_or_else(|e| e.into_inner()) = Some(path.to_owned());
    l
}

static LAST_PATH: Mutex<Option<std::path::PathBuf>> = Mutex::new(None);

fn cache_path_matches(path: &Path) -> bool {
    LAST_PATH
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_deref()
        == Some(path)
}

/// The overlay's combo as set in `config.toml` (the default when it cannot be read).
fn combo_now() -> Vec<PadButton> {
    let text = lco_core::config::Config::load()
        .map(|c| c.overlay_buttons)
        .unwrap_or_else(|_| lco_core::pad_combo::DEFAULT_COMBO.to_owned());
    lco_core::pad_combo::parse_combo(&text)
}

/// The buttons the console's input reader sees held on any pad right now.
static PAD_DOWN: Mutex<Vec<PadButton>> = Mutex::new(Vec::new());

/// The input reader calls this whenever the set of held pad buttons changes (empty: none). A load
/// releases held buttons, so [`reconcile_now`] waits while a button of the combo is down.
///
/// When a pass left a load delayed ([`DELAY_PENDING`]) and the combo is no longer held, the registered
/// release hook ([`set_release_hook`]) runs once, so the load is not left to the bounded retries.
pub fn set_pad_down(buttons: &[PadButton]) {
    let changed = {
        let mut d = PAD_DOWN.lock().unwrap_or_else(|e| e.into_inner());
        let changed = d.as_slice() != buttons;
        if changed {
            *d = buttons.to_vec();
        }
        changed
    };
    // combo_now() reads the config, so only look at it when a delayed load is waiting
    if changed && DELAY_PENDING.load(Ordering::SeqCst) {
        let released = take_release(&DELAY_PENDING, combo_held(&combo_now()));
        if released && let Some(h) = RELEASE_HOOK.get() {
            h();
        }
    }
}

/// A pass left a load delayed because a combo button was down and nothing has run since.
static DELAY_PENDING: AtomicBool = AtomicBool::new(false);

/// Called (no lock held) when the combo is released while a delayed load is pending.
static RELEASE_HOOK: std::sync::OnceLock<fn()> = std::sync::OnceLock::new();

/// Registers what to do on that release: the console queues a reconcile pass. Only the first call counts.
pub fn set_release_hook(f: fn()) {
    let _ = RELEASE_HOOK.set(f);
}

/// True once when a delayed load is pending and no combo button is held; clears the pending flag then.
fn take_release(pending: &AtomicBool, held: bool) -> bool {
    !held && pending.swap(false, Ordering::SeqCst)
}

fn note_report(pending: &AtomicBool, rep: &Report) {
    pending.store(
        matches!(rep, Report::Ran(o) if !o.delayed.is_empty()),
        Ordering::SeqCst,
    );
}

fn combo_held(combo: &[PadButton]) -> bool {
    let d = PAD_DOWN.lock().unwrap_or_else(|e| e.into_inner());
    combo.iter().any(|b| d.contains(b))
}

/// Serialises passes: the snapshot of [`ACTIVE`], the bus reads and the loads of one pass must not
/// interleave with another's (a pass that saw the overlay closed must not load the game layout after the
/// overlay-open hook's pass loaded neutral).
static RECONCILE: Mutex<()> = Mutex::new(());

/// [`reconcile`] with what the console has: [`ACTIVE`], the cached layouts file, the configured combo and
/// the held buttons ([`set_pad_down`]). Passes run one at a time; callers that report `retry()` should
/// try again shortly (a combo button was held or a load failed).
pub fn reconcile_now(p: &dyn Plumber) -> Report {
    update_and_reconcile(p, |_| {})
}

/// The player order was just changed by this process: puts the layout profiles on the pads they now belong to.
///
/// Profiles follow the player slot ([`crate::layout::Layouts::resolve_slot`]), so a new order means new
/// profiles. On stock InputPlumber a reorder recreates the virtual pads and the keep loop ([`crate::inputplumber::keep`])
/// reapplies everything by itself; on the in-place fork ([`Plumber::orders_in_place`]) nothing is recreated
/// and nothing else would notice, so this does the pass. It is a no-op on stock InputPlumber and under the
/// fake services, and it must only be called from the console (never the overlay: [`ACTIVE`] is a
/// process-local state there, and the console reapplies on the order change signal anyway), on a worker
/// thread, because a pass talks to the bus.
pub fn after_order(p: &dyn Plumber) -> Report {
    if crate::fakes_required() || !p.orders_in_place() {
        return Report::IpOff;
    }
    let rep = reconcile_now(p);
    rep.log();
    rep
}

/// Changes [`ACTIVE`] with `f` and reconciles, under one lock: when this returns, the pads match the new
/// state (unless the report says retry). The hooks use it so that, e.g., neutral is loaded before the
/// overlay child is spawned and no concurrent pass can undo it.
pub fn update_and_reconcile(p: &dyn Plumber, f: impl FnOnce(&mut Active)) -> Report {
    let _pass = RECONCILE.lock().unwrap_or_else(|e| e.into_inner());
    let overlay_was = active().overlay_open;
    f(&mut active_lock());
    if !overlay_was && active().overlay_open {
        // the in-game overlay (guide) opens: a radial menu closes without firing
        crate::layout_sets::close_menus();
    }
    if crate::fakes_required() {
        return Report::IpOff;
    }
    crate::inputplumber::probe_features_once(p);
    let rep = reconcile(p, &current_layouts(), &active(), &combo_now(), &combo_held);
    note_report(&DELAY_PENDING, &rep);
    if let Report::Ran(o) = &rep {
        for k in &o.reset_sets {
            crate::layout_sets::reset_pad(k);
        }
        // a load on a pad closes the radial menu it had open: the profile that opened it is gone
        for k in o.loaded.iter().chain(&o.reverted) {
            crate::layout_sets::note_loaded(k);
        }
    }
    rep
}

#[cfg(test)]
#[path = "layout_apply_tests.rs"]
mod tests;
