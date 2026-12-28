//! The model of the controller layout pages: who is edited, what a change is, the rows of a page, and what the
//! controllers can do. Pure, so that it is tested without a window. SPDX-License-Identifier: GPL-3.0-only
use super::menus;
use super::*;

/// What the row of a remapped button says between the button and its target.
pub(super) const ARROW: &str = "\u{2192}";

// ---- what the controllers can do

/// One pad as the layout pages need it.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct PadEnv {
    pub key: String,
    pub name: String,
    /// on for games
    pub on: bool,
    /// it has a virtual mouse for games
    pub mouse: bool,
    /// it has a virtual keyboard for games
    pub keyboard: bool,
    /// which controller a picture of it shows (`Pad::model`)
    pub model: &'static str,
}

/// What is there: InputPlumber, its pads, the gyro methods of the patched one, a motion sensor.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct Env {
    pub ip: bool,
    /// InputPlumber is installed (its program or its service file is there), running or not
    pub installed: bool,
    pub pads: Vec<PadEnv>,
    pub gyro_methods: bool,
    pub motion: bool,
    /// What the InputPlumber on the bus can do beyond stock (sets, layers, radial menus)
    pub features: LcoFeatures,
}

// ---- who is edited

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Slot {
    /// the layout for every controller (Settings)
    All,
    /// the layout of one controller for every game (Settings), by its key
    Pad(String),
    /// the layout of a game: its stable id and name
    Game { id: String, name: String },
    /// a layout profile: always its own layout, never a shared one
    Profile(ProfileRef),
}

/// A layout profile the editor is bound to: the Default profile (`id` none, global scope) or a named one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::live) struct ProfileRef {
    pub scope: layout::Scope,
    pub id: Option<String>,
}

impl ProfileRef {
    /// The Default profile.
    pub(super) fn default_profile() -> ProfileRef {
        ProfileRef {
            scope: layout::Scope::Global,
            id: None,
        }
    }
}

/// The layout a profile holds; a dangling one (deleted under the editor) shows the Default profile's.
fn profile_layout(l: &Layouts, p: &ProfileRef) -> PlayerLayout {
    let found = p.id.as_ref().and_then(|id| match &p.scope {
        layout::Scope::Global => l.global.profiles.get(id),
        layout::Scope::Game { key, .. } => l.games.get(key).and_then(|g| g.profiles.get(id)),
    });
    match found {
        Some(x) => x.layout.clone(),
        None => l.global.default.clone().unwrap_or_default(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Page {
    Layout,
    #[default]
    Buttons,
    Dpad,
    Triggers,
    Sticks,
    Gyro,
    /// the radial virtual menus a button can open
    Menus,
}

impl Page {
    pub(super) const ALL: [Page; 7] = [
        Page::Layout,
        Page::Buttons,
        Page::Dpad,
        Page::Triggers,
        Page::Sticks,
        Page::Gyro,
        Page::Menus,
    ];
    pub(super) fn id(self) -> &'static str {
        match self {
            Page::Layout => "layout",
            Page::Buttons => "buttons",
            Page::Dpad => "dpad",
            Page::Triggers => "triggers",
            Page::Sticks => "sticks",
            Page::Gyro => "gyro",
            Page::Menus => "menus",
        }
    }
    pub(super) fn title(self) -> &'static str {
        match self {
            Page::Layout => "Layout",
            Page::Buttons => "Buttons",
            Page::Dpad => "D-pad",
            Page::Triggers => "Triggers",
            Page::Sticks => "Joysticks",
            Page::Gyro => "Gyro",
            Page::Menus => "Virtual menus",
        }
    }
    pub(super) fn from_id(id: &str) -> Option<Page> {
        Page::ALL.into_iter().find(|p| p.id() == id)
    }
}

/// One change of one layout.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum G {
    Mode(GyroMode),
    /// 0 always, 1 while held, 2 toggled
    GateKind(u8),
    GateBtn(PadButton),
    Sens(f32),
    Space(Space),
    Smooth(u32),
    InvX(bool),
    InvY(bool),
}

/// What a new set, layer or menu is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Made {
    Set,
    Layer(LayerMode),
    Menu,
}

/// A part that is renamed or deleted: the set edited, the layer edited, a menu by its place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Part {
    Set,
    Layer,
    Menu(usize),
}

/// One change of one virtual menu.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum M {
    Stick(MenuStick),
    Act(Activation),
    Center(bool),
    Select(f32),
    Size(f32),
    Opacity(f32),
    /// an entry's label
    Label(usize, String),
    /// one place of an entry's chord; `None` takes it out
    Key(usize, usize, Option<Target>),
    /// a new entry with a chord of one key
    Add,
    Remove(usize),
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum What {
    /// a game or controller gets its own layout (a copy of the one it used) or goes back to the shared one
    Own(bool),
    /// the layout of the game or controller is replaced by the shared one
    Copy,
    /// the layout goes back to nothing at its level
    Reset,
    /// a button does something else; `None`: the default
    Button(PadButton, Option<Target>),
    Left(StickMode),
    Right(StickMode),
    /// a stick of a set or layer goes back to what is below it
    LeftFall,
    RightFall,
    Gyro(G),
    /// a new set, layer (of the set edited) or menu; with a button that then switches to it
    New(Made, Option<PadButton>),
    Rename(Part, String),
    Delete(Part),
    Menu(usize, M),
}

/// A change and where it goes; sent to the thread that writes the file.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Ed {
    pub slot: Slot,
    /// the key of the pad (empty: none is there)
    pub pad_key: String,
    /// its place among the pads
    pub idx: usize,
    /// the action set edited: 0 is the default one, n the nth extra set
    pub set: usize,
    /// the layer of that set that is edited
    pub layer: Option<usize>,
    pub what: What,
}

/// The key a pad's layout is kept under: its own, or `slotN` for a place with no pad.
fn store_key(pad_key: &str, idx: usize) -> String {
    if pad_key.is_empty() {
        slot_key(idx)
    } else {
        pad_key.to_string()
    }
}

/// The entry a game has for this player: under the pad's key, else under its place.
fn game_entry(l: &Layouts, game: &str, pad_key: &str, idx: usize) -> Option<String> {
    let g = l.games.get(game)?;
    let k = store_key(pad_key, idx);
    if g.players.contains_key(&k) {
        return Some(k);
    }
    let sk = slot_key(idx);
    g.players.contains_key(&sk).then_some(sk)
}

/// The layout shown for someone, and whether it is their own (else it is the shared one, read only).
pub(super) fn shown(l: &Layouts, slot: &Slot, pad_key: &str, idx: usize) -> (PlayerLayout, bool) {
    let shared = |k: &str| l.global_for(k).cloned().unwrap_or_default();
    match slot {
        Slot::All => (l.global.default.clone().unwrap_or_default(), true),
        Slot::Profile(p) => (profile_layout(l, p), true),
        Slot::Pad(k) => match l.global.pads.get(k) {
            Some(p) => (p.clone(), true),
            None => (l.global.default.clone().unwrap_or_default(), false),
        },
        Slot::Game { id, .. } => match game_entry(l, id, pad_key, idx) {
            Some(k) => (l.games[id].players[&k].clone(), true),
            // an app follows the layout it comes with, a game the shared one
            None => match lco_desktop::layout::shipped(id) {
                Some(p) => (p.clone(), false),
                None => (shared(pad_key), false),
            },
        },
    }
}

fn put(l: &mut Layouts, slot: &Slot, pad_key: &str, idx: usize, pl: PlayerLayout) {
    match slot {
        Slot::All => {
            l.global.default = (pl != PlayerLayout::default()).then_some(pl);
        }
        Slot::Profile(p) => match &p.id {
            None => l.global.default = (pl != PlayerLayout::default()).then_some(pl),
            Some(id) => {
                if let Some(x) = l.profile_layout_mut(&p.scope, id) {
                    *x = pl;
                }
            }
        },
        Slot::Pad(k) => {
            l.global.pads.insert(k.clone(), pl);
        }
        Slot::Game { id, name } => {
            let k = game_entry(l, id, pad_key, idx).unwrap_or_else(|| store_key(pad_key, idx));
            l.set_game_player(id, name, &k, pl);
        }
    }
}

fn clear(l: &mut Layouts, slot: &Slot, pad_key: &str, idx: usize) {
    match slot {
        Slot::All => l.global.default = None,
        Slot::Profile(p) => match &p.id {
            None => l.global.default = None,
            Some(id) => {
                if let Some(x) = l.profile_layout_mut(&p.scope, id) {
                    *x = PlayerLayout::default();
                }
            }
        },
        Slot::Pad(k) => {
            l.global.pads.remove(k);
        }
        Slot::Game { id, .. } => {
            l.use_global(id, &store_key(pad_key, idx));
            l.use_global(id, &slot_key(idx));
        }
    }
    l.prune_empty();
}

/// The first button a gate can use (not Home, not the overlay's).
fn first_gate(combo: &[PadButton]) -> PadButton {
    [PadButton::Lt, PadButton::Rt, PadButton::Lb, PadButton::Rb]
        .into_iter()
        .find(|b| !combo.contains(b))
        .unwrap_or(PadButton::A)
}

fn gyro_edit(pl: &mut PlayerLayout, g: &G, combo: &[PadButton]) {
    let c = pl.gyro.get_or_insert_with(GyroCfg::default);
    let held = match c.enable {
        Gate::Hold(b) | Gate::Toggle(b) => b,
        Gate::Always => first_gate(combo),
    };
    match g {
        G::Mode(m) => c.mode = *m,
        G::GateKind(0) => c.enable = Gate::Always,
        G::GateKind(1) => c.enable = Gate::Hold(held),
        G::GateKind(_) => c.enable = Gate::Toggle(held),
        G::GateBtn(b) => {
            c.enable = match c.enable {
                Gate::Toggle(_) => Gate::Toggle(*b),
                _ => Gate::Hold(*b),
            }
        }
        G::Sens(v) => c.sens = v.clamp(0.01, 100.0),
        G::Space(s) => c.space = *s,
        G::Smooth(v) => c.smoothing_ms = (*v).min(500),
        G::InvX(on) => c.invert_x = *on,
        G::InvY(on) => c.invert_y = *on,
    }
    if *c == GyroCfg::default() {
        pl.gyro = None;
    }
}

/// The binds of one place: the default set's, an extra set's or a layer's. A stick that is `None` falls
/// through to what is below.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Binds {
    pub buttons: Vec<Remap>,
    pub left: Option<StickMode>,
    pub right: Option<StickMode>,
}

/// The layers of set `set` (0: the default set).
pub(super) fn layers_of(pl: &PlayerLayout, set: usize) -> &[ActionLayer] {
    match set.checked_sub(1) {
        None => &pl.layers,
        Some(k) => pl.sets.get(k).map_or(&[], |s| &s.layers),
    }
}

/// The binds of a set or of one of its layers; `None` when there is no such place.
pub(super) fn binds(pl: &PlayerLayout, set: usize, layer: Option<usize>) -> Option<Binds> {
    match (set.checked_sub(1), layer) {
        (None, None) => Some(Binds {
            buttons: pl.buttons.clone(),
            left: Some(pl.left.clone()),
            right: Some(pl.right.clone()),
        }),
        (None, Some(k)) => pl.layers.get(k).map(layer_binds),
        (Some(s), None) => pl.sets.get(s).map(|s| Binds {
            buttons: s.buttons.clone(),
            left: s.left.clone(),
            right: s.right.clone(),
        }),
        (Some(s), Some(k)) => pl.sets.get(s)?.layers.get(k).map(layer_binds),
    }
}

fn layer_binds(l: &ActionLayer) -> Binds {
    Binds {
        buttons: l.buttons.clone(),
        left: l.left.clone(),
        right: l.right.clone(),
    }
}

/// Writes the binds of a place back; false when there is no such place.
fn put_binds(pl: &mut PlayerLayout, set: usize, layer: Option<usize>, b: Binds) -> bool {
    match (set.checked_sub(1), layer) {
        (None, None) => {
            pl.buttons = b.buttons;
            pl.left = b.left.unwrap_or(StickMode::Stick);
            pl.right = b.right.unwrap_or(StickMode::Stick);
        }
        (s, Some(k)) => {
            let list = match s {
                None => Some(&mut pl.layers),
                Some(s) => pl.sets.get_mut(s).map(|s| &mut s.layers),
            };
            let Some(l) = list.and_then(|v| v.get_mut(k)) else {
                return false;
            };
            (l.buttons, l.left, l.right) = (b.buttons, b.left, b.right);
        }
        (Some(s), None) => {
            let Some(x) = pl.sets.get_mut(s) else {
                return false;
            };
            (x.buttons, x.left, x.right) = (b.buttons, b.left, b.right);
        }
    }
    true
}

/// The layout as the page of one place shows it: the buttons and sticks are that place's own, a stick that
/// falls through shows as a normal one. The default set with no layer is the layout itself.
pub(super) fn scoped(pl: &PlayerLayout, set: usize, layer: Option<usize>) -> PlayerLayout {
    let mut v = pl.clone();
    if (set, layer) != (0, None)
        && let Some(b) = binds(pl, set, layer)
    {
        v.buttons = b.buttons;
        v.left = b.left.unwrap_or(StickMode::Stick);
        v.right = b.right.unwrap_or(StickMode::Stick);
    }
    v
}

/// The first id `<letter><n>` that `taken` does not know.
fn free_id(letter: char, taken: impl Fn(&str) -> bool) -> (String, usize) {
    (1..)
        .map(|n| (format!("{letter}{n}"), n))
        .find(|(id, _)| !taken(id))
        .expect("there are only a few ids in use")
}

/// Takes every remap of buttons out of the default set and the extra sets whose target `gone` says is gone.
fn purge(pl: &mut PlayerLayout, gone: impl Fn(&Target) -> bool) {
    pl.buttons.retain(|r| !gone(&r.to));
    for s in &mut pl.sets {
        s.buttons.retain(|r| !gone(&r.to));
    }
}

/// A name as the file takes it: trimmed, at most 24 characters; empty when nothing is left.
fn clip_name(n: &str) -> String {
    n.trim().chars().take(24).collect()
}

/// A change of the sets, layers and menus: what it dropped is said in the returned warnings.
fn edit_parts(pl: &mut PlayerLayout, ed: &Ed) -> Vec<String> {
    let (set, layer) = (ed.set, ed.layer);
    let mut w = vec![];
    match &ed.what {
        What::New(made, bind) => {
            let target = match made {
                Made::Set => {
                    if pl.sets.len() >= MAX_SETS {
                        return vec![format!("Up to {MAX_SETS} sets.")];
                    }
                    let (id, n) = free_id('s', |i| pl.sets.iter().any(|s| s.id == i));
                    pl.sets.push(ActionSet {
                        id: id.clone(),
                        name: format!("Set {}", n + 1),
                        ..ActionSet::default()
                    });
                    Target::Set(id)
                }
                Made::Layer(mode) => {
                    let n = layers_of(pl, set).len();
                    if n >= MAX_LAYERS {
                        return vec![format!("Up to {MAX_LAYERS} layers in a set.")];
                    }
                    let taken = |i: &str| {
                        pl.layers
                            .iter()
                            .chain(pl.sets.iter().flat_map(|s| s.layers.iter()))
                            .any(|l| l.id == i)
                    };
                    let (id, k) = free_id('l', taken);
                    let l = ActionLayer {
                        id: id.clone(),
                        name: format!("Layer {k}"),
                        ..ActionLayer::default()
                    };
                    match set.checked_sub(1).and_then(|s| pl.sets.get_mut(s)) {
                        Some(s) => s.layers.push(l),
                        None => pl.layers.push(l),
                    }
                    Target::Layer { id, mode: *mode }
                }
                Made::Menu => {
                    if pl.menus.len() >= MAX_MENUS {
                        return vec![format!("Up to {MAX_MENUS} virtual menus.")];
                    }
                    let (id, n) = free_id('m', |i| pl.menus.iter().any(|m| m.id == i));
                    pl.menus.push(new_menu(&id, &format!("Menu {n}")));
                    Target::Menu(id)
                }
            };
            // the button that switches to it (never inside a layer)
            if let (Some(from), None) = (bind, layer)
                && let Some(mut b) = binds(pl, set, None)
            {
                b.buttons.retain(|r| r.from != *from);
                b.buttons.push(Remap {
                    from: *from,
                    to: target,
                });
                put_binds(pl, set, None, b);
            }
        }
        What::Rename(part, name) => {
            let name = clip_name(name);
            if name.is_empty() {
                return w;
            }
            match part {
                Part::Set => {
                    if let Some(s) = set.checked_sub(1).and_then(|s| pl.sets.get_mut(s)) {
                        s.name = name;
                    }
                }
                Part::Layer => {
                    let list = match set.checked_sub(1) {
                        None => Some(&mut pl.layers),
                        Some(s) => pl.sets.get_mut(s).map(|s| &mut s.layers),
                    };
                    if let Some(l) = list.and_then(|v| v.get_mut(layer.unwrap_or(usize::MAX))) {
                        l.name = name;
                    }
                }
                Part::Menu(i) => {
                    if let Some(m) = pl.menus.get_mut(*i) {
                        m.name = name;
                    }
                }
            }
        }
        What::Delete(part) => match part {
            Part::Set => {
                if let Some(s) = set.checked_sub(1).filter(|s| *s < pl.sets.len()) {
                    let id = pl.sets.remove(s).id;
                    purge(pl, |t| matches!(t, Target::Set(x) if *x == id));
                }
            }
            Part::Layer => {
                let list = match set.checked_sub(1) {
                    None => Some(&mut pl.layers),
                    Some(s) => pl.sets.get_mut(s).map(|s| &mut s.layers),
                };
                let at = layer.unwrap_or(usize::MAX);
                if let Some(list) = list.filter(|v| at < v.len()) {
                    let id = list.remove(at).id;
                    purge(pl, |t| matches!(t, Target::Layer { id: x, .. } if *x == id));
                }
            }
            Part::Menu(i) => {
                if *i < pl.menus.len() {
                    let id = pl.menus.remove(*i).id;
                    purge(pl, |t| matches!(t, Target::Menu(x) if *x == id));
                }
            }
        },
        What::Menu(i, m) => {
            if let Some(menu) = pl.menus.get_mut(*i) {
                edit_menu(menu, m, &mut w);
            }
        }
        _ => {}
    }
    w
}

/// A menu with two entries (a menu with fewer is dropped by the file's check).
fn new_menu(id: &str, name: &str) -> VirtualMenu {
    VirtualMenu {
        id: id.into(),
        name: name.into(),
        entries: (1..=2)
            .map(|n| MenuEntry {
                label: format!("Item {n}"),
                chord: vec![Target::Key(format!("Key{n}"))],
            })
            .collect(),
        ..VirtualMenu::default()
    }
}

fn edit_menu(m: &mut VirtualMenu, c: &M, w: &mut Vec<String>) {
    match c {
        M::Stick(s) => m.stick = *s,
        M::Act(a) => m.activation = *a,
        M::Center(on) => m.center_cancel = *on,
        M::Select(v) => m.select_deflection = v.clamp(0.2, 0.9),
        M::Size(v) => m.size = v.clamp(0.2, 0.7),
        M::Opacity(v) => m.opacity = v.clamp(0.3, 1.0),
        M::Label(i, t) => {
            let t: String = t.trim().chars().take(16).collect();
            if let (false, Some(e)) = (t.is_empty(), m.entries.get_mut(*i)) {
                e.label = t;
            }
        }
        M::Key(i, at, t) => {
            let Some(e) = m.entries.get_mut(*i) else {
                return;
            };
            if let Some(t) = t
                && e.chord.iter().enumerate().any(|(j, x)| j != *at && x == t)
            {
                w.push("That key is already in this entry.".into());
                return;
            }
            match t {
                Some(t) if *at < e.chord.len() => e.chord[*at] = t.clone(),
                Some(t) if e.chord.len() < MAX_CHORD => e.chord.push(t.clone()),
                Some(_) => w.push(format!("Up to {MAX_CHORD} keys in an entry.")),
                None if e.chord.len() > 1 && *at < e.chord.len() => {
                    e.chord.remove(*at);
                }
                None => {}
            }
        }
        M::Add => {
            if m.entries.len() >= MAX_ENTRIES {
                w.push(format!("Up to {MAX_ENTRIES} entries in a menu."));
            } else {
                // the smallest number no entry uses yet, so a removal never leaves a repeated label
                let n = (1..)
                    .find(|n| !m.entries.iter().any(|e| e.label == format!("Item {n}")))
                    .unwrap_or(1);
                m.entries.push(MenuEntry {
                    label: format!("Item {n}"),
                    chord: vec![Target::Key("KeyA".into())],
                });
            }
        }
        M::Remove(i) => {
            if m.entries.len() <= MIN_ENTRIES {
                w.push(format!("A menu needs {MIN_ENTRIES} entries at least."));
            } else if *i < m.entries.len() {
                m.entries.remove(*i);
            }
        }
    }
}

impl Ed {
    /// Does the change to `l`. The warnings say what the layout dropped to stay valid. A layout that is not
    /// the slot's own is never edited.
    pub(super) fn apply(&self, l: &mut Layouts, combo: &[PadButton]) -> Vec<String> {
        let (cur, own) = shown(l, &self.slot, &self.pad_key, self.idx);
        let mut pl = match &self.what {
            What::Own(true) => {
                if !own {
                    put(l, &self.slot, &self.pad_key, self.idx, cur);
                }
                return vec![];
            }
            What::Own(false) | What::Reset => {
                clear(l, &self.slot, &self.pad_key, self.idx);
                return vec![];
            }
            What::Copy => {
                match &self.slot {
                    Slot::Game { id, name } => {
                        let k = game_entry(l, id, &self.pad_key, self.idx)
                            .unwrap_or_else(|| store_key(&self.pad_key, self.idx));
                        if let Some(p) = lco_desktop::layout::shipped(id) {
                            l.set_game_player(id, name, &k, p.clone());
                        } else if !l.copy_global_to_game(id, name, &self.pad_key, &k) {
                            l.set_game_player(id, name, &k, PlayerLayout::default());
                        }
                    }
                    Slot::Pad(k) => {
                        let g = l.global.default.clone().unwrap_or_default();
                        l.global.pads.insert(k.clone(), g);
                    }
                    Slot::All | Slot::Profile(_) => {}
                }
                return vec![];
            }
            _ if !own => return vec![],
            _ => cur,
        };
        let (set, layer) = (self.set, self.layer);
        let mut said = vec![];
        match &self.what {
            What::Button(from, to) => {
                if let Some(mut b) = binds(&pl, set, layer) {
                    let at = b.buttons.iter().position(|r| r.from == *from);
                    match (at, to) {
                        (Some(i), None) => {
                            b.buttons.remove(i);
                        }
                        (Some(i), Some(t)) => b.buttons[i].to = t.clone(),
                        (None, Some(t)) => b.buttons.push(Remap {
                            from: *from,
                            to: t.clone(),
                        }),
                        (None, None) => {}
                    }
                    put_binds(&mut pl, set, layer, b);
                }
            }
            What::Left(m) => {
                if let Some(mut b) = binds(&pl, set, layer) {
                    b.left = Some(m.clone());
                    if *m == StickMode::Swap {
                        b.right = Some(StickMode::Stick);
                    }
                    put_binds(&mut pl, set, layer, b);
                }
            }
            What::Right(m) => {
                if let Some(mut b) = binds(&pl, set, layer) {
                    b.right = Some(m.clone());
                    put_binds(&mut pl, set, layer, b);
                }
            }
            What::LeftFall | What::RightFall => {
                if let Some(mut b) = binds(&pl, set, layer) {
                    if self.what == What::LeftFall {
                        b.left = None;
                    } else {
                        b.right = None;
                    }
                    put_binds(&mut pl, set, layer, b);
                }
            }
            What::Gyro(g) => gyro_edit(&mut pl, g, combo),
            What::New(..) | What::Rename(..) | What::Delete(_) | What::Menu(..) => {
                said = edit_parts(&mut pl, self);
            }
            _ => {}
        }
        let mut w = pl.validate(combo);
        said.append(&mut w);
        put(l, &self.slot, &self.pad_key, self.idx, pl);
        said
    }
}

// ---- targets

fn spaced(name: &str) -> String {
    let mut o = String::new();
    let mut prev_lower = false;
    for c in name.chars() {
        if c.is_uppercase() && prev_lower {
            o.push(' ');
        }
        prev_lower = c.is_lowercase() || c.is_ascii_digit() && prev_lower;
        o.push(c);
    }
    o
}

/// A button's name on the pad with this key (empty: Xbox-style); same table as the overlay.
pub(super) fn btn_name(b: PadButton, key: &str) -> String {
    match b {
        PadButton::Up => "D-pad Up",
        PadButton::Down => "D-pad Down",
        PadButton::Left => "D-pad Left",
        PadButton::Right => "D-pad Right",
        b => b.label_for(key),
    }
    .to_string()
}

pub(super) fn btn_by_name(n: &str) -> Option<PadButton> {
    PadButton::ALL.into_iter().find(|b| b.name() == n)
}

const MOUSE: [(MouseBtn, &str, &str); 5] = [
    (MouseBtn::Left, "left", "Left mouse button"),
    (MouseBtn::Right, "right", "Right mouse button"),
    (MouseBtn::Middle, "middle", "Middle mouse button"),
    (MouseBtn::Side, "side", "Side mouse button"),
    (MouseBtn::Extra, "extra", "Extra mouse button"),
];

/// The keys the picker offers, in the order of the drawn keyboard: its rows from the left, the top row first.
/// The theme draws exactly these, so every key it shows can be picked.
/// The names are spelled as in the KEYS list of lco-desktop (KeyCapslock, KeyNumlock, KeyKpdot), which is also how the
/// theme's key table spells them; a name that list does not have is dropped by the filter.
pub(super) fn key_list() -> Vec<String> {
    const ROWS: &str = "Esc F1 F2 F3 F4 F5 F6 F7 F8 F9 F10 F11 F12 Sysrq ScrollLock Pause \
        Grave 1 2 3 4 5 6 7 8 9 0 Minus Equal Backspace Insert Home PageUp Numlock KpSlash KpAsterisk KpMinus \
        Tab Q W E R T Y U I O P LeftBrace RightBrace Backslash Delete End PageDown Kp7 Kp8 Kp9 KpPlus \
        Capslock A S D F G H J K L Semicolon Apostrophe Enter Kp4 Kp5 Kp6 \
        LeftShift Z X C V B N M Comma Dot Slash RightShift Up Kp1 Kp2 Kp3 KpEnter \
        LeftCtrl LeftMeta LeftAlt Space RightAlt RightMeta Compose RightCtrl Left Down Right Kp0 Kpdot";
    ROWS.split_whitespace()
        .map(|k| format!("Key{k}"))
        .filter(|k| layout::is_key(k))
        .collect()
}

pub(super) fn key_label(k: &str) -> String {
    format!("Key {}", key_name(k))
}

/// A key as the theme's key table names it ("Keypad 7", "Caps Lock", "Period"); the rest are the evdev name, spaced.
pub(super) fn key_name(k: &str) -> String {
    let n = k.strip_prefix("Key").unwrap_or(k);
    let irregular = match n {
        "Esc" => "Escape",
        "Sysrq" => "Print Screen",
        "Grave" => "Grave accent",
        "Equal" => "Equals",
        "Numlock" => "Num Lock",
        "Capslock" => "Caps Lock",
        "LeftBrace" => "Left bracket",
        "RightBrace" => "Right bracket",
        "Dot" => "Period",
        "Up" => "Up arrow",
        "Down" => "Down arrow",
        "Left" => "Left arrow",
        "Right" => "Right arrow",
        "Compose" => "Menu",
        "KpSlash" => "Keypad /",
        "KpAsterisk" => "Keypad *",
        "KpMinus" => "Keypad -",
        "KpPlus" => "Keypad +",
        "KpEnter" => "Keypad Enter",
        "Kpdot" => "Keypad .",
        _ => "",
    };
    if !irregular.is_empty() {
        return irregular.into();
    }
    match n.strip_prefix("Kp") {
        Some(d) if d.len() == 1 && d.chars().all(|c| c.is_ascii_digit()) => format!("Keypad {d}"),
        _ => spaced(n),
    }
}

/// A key or mouse button as a member of a chord: "W", "Left Shift", "Left mouse button".
pub(super) fn short_label(t: &Target) -> String {
    match t {
        Target::Key(k) => key_name(k),
        t => label_in(&Some(t.clone()), "", &PlayerLayout::default()),
    }
}

/// What a key or mouse button picked "together" does to what a button presses now: it joins, or when it
/// is there already it leaves. A chord of one member is that member; with none left, the default.
pub(super) fn toggled(
    now: &Option<Target>,
    member: Target,
) -> Result<Option<Target>, &'static str> {
    if !matches!(member, Target::Key(_) | Target::Mouse(_)) {
        return Err("Only keys and mouse buttons go together");
    }
    Ok(match now {
        Some(t @ (Target::Key(_) | Target::Mouse(_))) if *t == member => None,
        Some(t @ (Target::Key(_) | Target::Mouse(_))) => {
            Some(Target::Chord(vec![t.clone(), member]))
        }
        Some(Target::Chord(ms)) if ms.contains(&member) => {
            let rest: Vec<Target> = ms.iter().filter(|t| **t != member).cloned().collect();
            match rest.len() {
                0 => None,
                1 => rest.into_iter().next(),
                _ => Some(Target::Chord(rest)),
            }
        }
        Some(Target::Chord(ms)) if ms.len() >= MAX_CHORD => return Err("At most 4 together"),
        Some(Target::Chord(ms)) => {
            let mut v = ms.clone();
            v.push(member);
            Some(Target::Chord(v))
        }
        // nothing, a pad button, a set, a layer or a menu is replaced by the member
        _ => Some(member),
    })
}

/// The id of a target in the picker: "default", "none", "pad:a", "mouse:left", "key:KeyW", "set:s1",
/// "layer:hold:l1", "layer:toggle:l1", "menu:m1", "chord:key:KeyW+mouse:left".
pub(super) fn target_id(t: &Option<Target>) -> String {
    match t {
        None => "default".into(),
        Some(Target::None) => "none".into(),
        Some(Target::Pad(b)) => format!("pad:{}", b.name()),
        Some(Target::Mouse(m)) => format!(
            "mouse:{}",
            MOUSE.iter().find(|x| x.0 == *m).map_or("left", |x| x.1)
        ),
        Some(Target::Key(k)) => format!("key:{k}"),
        Some(Target::Set(s)) => format!("set:{s}"),
        Some(Target::Layer { id, mode }) => format!("layer:{}:{id}", mode_id(*mode)),
        Some(Target::Menu(m)) => format!("menu:{m}"),
        Some(Target::Chord(ms)) => format!(
            "chord:{}",
            ms.iter()
                .map(|t| target_id(&Some(t.clone())))
                .collect::<Vec<_>>()
                .join("+")
        ),
    }
}

fn mode_id(m: LayerMode) -> &'static str {
    match m {
        LayerMode::Hold => "hold",
        LayerMode::Toggle => "toggle",
    }
}

/// The target of a picker id; the outer `None` is an id that is none.
pub(super) fn parse_target(id: &str) -> Option<Option<Target>> {
    Some(match id {
        "default" => None,
        "none" => Some(Target::None),
        _ => {
            let (kind, v) = id.split_once(':')?;
            match kind {
                "pad" => Some(Target::Pad(btn_by_name(v)?)),
                "mouse" => Some(Target::Mouse(MOUSE.iter().find(|x| x.1 == v)?.0)),
                "key" if layout::is_key(v) => Some(Target::Key(v.to_string())),
                "chord" => {
                    // only keys and mouse buttons go together, 2 to MAX_CHORD of them
                    let ms = v
                        .split('+')
                        .map(|p| match parse_target(p) {
                            Some(Some(t @ (Target::Key(_) | Target::Mouse(_)))) => Some(t),
                            _ => None,
                        })
                        .collect::<Option<Vec<_>>>()?;
                    if !(2..=MAX_CHORD).contains(&ms.len()) {
                        return None;
                    }
                    Some(Target::Chord(ms))
                }
                "set" if v == "base" || layout::valid_id(v) => Some(Target::Set(v.to_string())),
                "menu" if layout::valid_id(v) => Some(Target::Menu(v.to_string())),
                "layer" => {
                    let (m, id) = v.split_once(':')?;
                    let mode = match m {
                        "hold" => LayerMode::Hold,
                        "toggle" => LayerMode::Toggle,
                        _ => return None,
                    };
                    layout::valid_id(id).then(|| Target::Layer {
                        id: id.to_string(),
                        mode,
                    })
                }
                _ => return None,
            }
        }
    })
}

/// What a picker id that makes something new means ("set:+", "layer:hold:+", "menu:+").
pub(super) fn new_part(choice: &str) -> Option<Made> {
    Some(match choice {
        "set:+" => Made::Set,
        "layer:hold:+" => Made::Layer(LayerMode::Hold),
        "layer:toggle:+" => Made::Layer(LayerMode::Toggle),
        "menu:+" => Made::Menu,
        _ => return None,
    })
}

pub(super) fn target_label(t: &Option<Target>, key: &str) -> String {
    label_in(t, key, &PlayerLayout::default())
}

/// The name of set `id` in `pl`.
fn set_name<'a>(pl: &'a PlayerLayout, id: &'a str) -> &'a str {
    pl.sets
        .iter()
        .find(|s| s.id == id)
        .map_or(if id == "base" { "Default set" } else { id }, |s| &s.name)
}

/// The name of the layer `id`, wherever it is.
fn layer_name<'a>(pl: &'a PlayerLayout, id: &'a str) -> &'a str {
    pl.layers
        .iter()
        .chain(pl.sets.iter().flat_map(|s| s.layers.iter()))
        .find(|l| l.id == id)
        .map_or(id, |l| &l.name)
}

/// A target as the person reads it; the names of sets, layers and menus come from `pl`.
pub(super) fn label_in(t: &Option<Target>, key: &str, pl: &PlayerLayout) -> String {
    match t {
        None => "Default".into(),
        Some(Target::None) => "Does nothing".into(),
        Some(Target::Pad(b)) => btn_name(*b, key),
        Some(Target::Mouse(m)) => MOUSE
            .iter()
            .find(|x| x.0 == *m)
            .map_or("Mouse", |x| x.2)
            .into(),
        Some(Target::Key(k)) => key_label(k),
        Some(Target::Set(s)) => format!("Switch to {}", set_name(pl, s)),
        Some(Target::Layer { id, mode }) => {
            format!("Layer ({}): {}", mode_id(*mode), layer_name(pl, id))
        }
        Some(Target::Chord(ms)) => ms.iter().map(short_label).collect::<Vec<_>>().join(" + "),
        Some(Target::Menu(m)) => format!(
            "Virtual menu: {}",
            pl.menus
                .iter()
                .find(|x| x.id == *m)
                .map_or(m.as_str(), |x| &x.name)
        ),
    }
}

/// The note of a picker item that cannot be used with the InputPlumber that is there.
pub(super) const NEEDS_PATCHED: &str = "Needs the patched InputPlumber";

/// Where a button is edited: the layout, its set and layer, and what the InputPlumber can do.
pub(super) struct Where<'a> {
    pub full: &'a PlayerLayout,
    pub set: usize,
    pub layer: Option<usize>,
    pub feat: LcoFeatures,
}

/// What a button can become: the default, nothing, another button, a mouse button, a key. The target it has
/// now is there even if it is none of those.
#[cfg(test)]
pub(super) fn target_choices(
    from: PadButton,
    now: &Option<Target>,
    combo: &[PadButton],
    key: &str,
) -> Vec<(String, String)> {
    let full = PlayerLayout::default();
    let at = Where {
        full: &full,
        set: 0,
        layer: None,
        feat: LcoFeatures::NONE,
    };
    let mut l = target_choices_in(from, now, combo, key, &at).0;
    // (the plain list has none of the greyed items for sets, layers and menus)
    l.retain(|c| !c.0.starts_with("locked:"));
    l
}

/// As [`target_choices`], in a set or layer, with the items for sets, layers and menus (in a layer there are
/// none), and a note for each item that cannot be used (empty when it can).
pub(super) fn target_choices_in(
    from: PadButton,
    now: &Option<Target>,
    combo: &[PadButton],
    key: &str,
    at: &Where,
) -> (Vec<(String, String)>, Vec<String>) {
    let here = (at.set, at.layer) != (0, None);
    let mut l: Vec<Option<Target>> = vec![None, Some(Target::None)];
    // "plain here": the button's own press, whatever the set below it says
    if here {
        l.push(Some(Target::Pad(from)));
    }
    l.extend(
        PadButton::ALL
            .into_iter()
            .filter(|b| *b != from && *b != PadButton::Guide && !combo.contains(b))
            .map(|b| Some(Target::Pad(b))),
    );
    l.extend(MOUSE.iter().map(|m| Some(Target::Mouse(m.0))));
    l.extend(key_list().into_iter().map(|k| Some(Target::Key(k))));
    if !l.contains(now) {
        // a value the picker draws as a plain choice stands with the plain ones, not after the keys
        let plain = match now {
            Some(Target::Set(_) | Target::Layer { .. } | Target::Menu(_)) => true,
            Some(Target::Pad(b)) => *b == from,
            _ => false,
        };
        if plain {
            l.insert(2 + usize::from(here), now.clone());
        } else {
            l.push(now.clone());
        }
    }
    let mut out: Vec<(String, String)> = l
        .iter()
        .map(|t| {
            let text = match t {
                None if at.layer.is_some() => "Falls through".into(),
                None if here => "Inherited".into(),
                Some(Target::Pad(b)) if here && *b == from => "Plain here".into(),
                t => label_in(t, key, at.full),
            };
            (target_id(t), text)
        })
        .collect();
    let mut notes = vec![String::new(); out.len()];
    // sets, layers and menus: not inside a layer. They stand after "Does nothing", before the
    // long lists of buttons and keys, so a pad reaches them in a few presses.
    if at.layer.is_none() {
        let first = 2 + usize::from(here);
        let mut extra: Vec<(String, String)> = vec![];
        let mut extra_notes: Vec<String> = vec![];
        let have = out.clone();
        let mut add = |id: String, text: String, note: &str, _: &mut Vec<(String, String)>| {
            if !have.iter().chain(extra.iter()).any(|c| c.0 == id) {
                extra.push((id, text));
                extra_notes.push(note.into());
            }
        };
        let f = at.feat;
        if f.sets {
            for i in (0..at.full.set_count()).filter(|i| *i != at.set) {
                let id = at.full.set_id(i).to_string();
                let t = label_in(&Some(Target::Set(id.clone())), key, at.full);
                add(format!("set:{id}"), t, "", &mut out);
            }
            add("set:+".into(), "Switch to a new set".into(), "", &mut out);
        } else {
            add(
                "locked:set".into(),
                "Switch to set...".into(),
                NEEDS_PATCHED,
                &mut out,
            );
        }
        for mode in [LayerMode::Hold, LayerMode::Toggle] {
            let name = mode_id(mode);
            if f.layers {
                for ly in layers_of(at.full, at.set) {
                    let t = Target::Layer {
                        id: ly.id.clone(),
                        mode,
                    };
                    add(
                        target_id(&Some(t.clone())),
                        label_in(&Some(t), key, at.full),
                        "",
                        &mut out,
                    );
                }
                add(
                    format!("layer:{name}:+"),
                    format!("Layer ({name}): New"),
                    "",
                    &mut out,
                );
            } else {
                add(
                    format!("locked:layer:{name}"),
                    format!("Layer ({name})"),
                    NEEDS_PATCHED,
                    &mut out,
                );
            }
        }
        if f.menus {
            for m in &at.full.menus {
                let t = Some(Target::Menu(m.id.clone()));
                add(target_id(&t), label_in(&t, key, at.full), "", &mut out);
            }
            add("menu:+".into(), "Virtual menu: New".into(), "", &mut out);
        } else {
            add(
                "locked:menu".into(),
                "Virtual menu...".into(),
                NEEDS_PATCHED,
                &mut out,
            );
        }
        out.splice(first..first, extra);
        notes.splice(first..first, extra_notes);
    }
    // the picker's strip is the plain ids as a prefix (its own pad button counts as plain): a current set,
    // layer or menu was appended after the keys, so the plain ones move up, in order
    let own = format!("pad:{}", from.name());
    let plain = |id: &str| {
        id == own
            || !(id.starts_with("pad:")
                || id.starts_with("mouse:")
                || id.starts_with("key:")
                || id.starts_with("chord:"))
    };
    let (mut o, mut n): (Vec<_>, Vec<_>) = (vec![], vec![]);
    let (mut o2, mut n2): (Vec<_>, Vec<_>) = (vec![], vec![]);
    for (c, note) in out.into_iter().zip(notes) {
        if plain(&c.0) {
            o.push(c);
            n.push(note);
        } else {
            o2.push(c);
            n2.push(note);
        }
    }
    o.extend(o2);
    n.extend(n2);
    (o, n)
}

// ---- sticks

fn stick_id(m: &StickMode) -> &'static str {
    match m {
        StickMode::Stick => "stick",
        StickMode::Swap => "swap",
        StickMode::Keys { .. } => "keys",
        StickMode::Wasd(_) => "wasd",
        StickMode::Arrows(_) => "arrows",
        StickMode::Mouse { .. } => "mouse",
    }
}

fn stick_dz(m: &StickMode) -> Option<f32> {
    match m {
        StickMode::Keys { deadzone, .. } => Some(*deadzone),
        StickMode::Wasd(d) | StickMode::Arrows(d) => Some(*d),
        _ => None,
    }
}

fn stick_speed(m: &StickMode) -> Option<u32> {
    match m {
        StickMode::Mouse { speed_pps } => Some(*speed_pps),
        _ => None,
    }
}

/// The mode a picker id means; the dead zone or speed of the mode it replaces stays.
fn stick_from(id: &str, prev: &StickMode) -> Option<StickMode> {
    let dz = stick_dz(prev).unwrap_or(0.3);
    Some(match id {
        "stick" => StickMode::Stick,
        "swap" => StickMode::Swap,
        "mouse" => StickMode::Mouse {
            speed_pps: stick_speed(prev).unwrap_or(800),
        },
        "wasd" => StickMode::Wasd(dz),
        "arrows" => StickMode::Arrows(dz),
        "keys" if matches!(prev, StickMode::Keys { .. }) => prev.clone(),
        _ => return None,
    })
}

fn with_dz(m: &StickMode, d: f32) -> Option<StickMode> {
    Some(match m {
        StickMode::Keys {
            up,
            down,
            left,
            right,
            ..
        } => StickMode::Keys {
            up: up.clone(),
            down: down.clone(),
            left: left.clone(),
            right: right.clone(),
            deadzone: d,
        },
        StickMode::Wasd(_) => StickMode::Wasd(d),
        StickMode::Arrows(_) => StickMode::Arrows(d),
        _ => return None,
    })
}

// ---- rows

/// A row of the page, before it is a slint value.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct LRow {
    pub id: String,
    pub kind: &'static str,
    pub label: String,
    pub text: String,
    pub help: String,
    pub badge: String,
    pub enabled: bool,
    pub flag: bool,
    pub num: f64,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub unit: String,
    pub choices: Vec<(String, String)>,
    /// Beside each choice, why it cannot be used (empty: it can); empty when all can
    pub notes: Vec<String>,
    pub selected: i64,
    pub inherited: bool,
}

impl LRow {
    fn new(id: &str, kind: &'static str, label: &str) -> LRow {
        LRow {
            id: id.into(),
            kind,
            label: label.into(),
            enabled: true,
            selected: -1,
            ..LRow::default()
        }
    }
    /// A heading of a group of rows; never focused.
    pub(super) fn section(id: &str, label: &str) -> LRow {
        LRow::new(id, "section", label)
    }
    pub(super) fn info(id: &str, label: &str, text: &str) -> LRow {
        LRow {
            text: text.into(),
            ..LRow::new(id, "info", label)
        }
    }
    pub(super) fn button(id: &str, label: &str, help: &str) -> LRow {
        LRow {
            help: help.into(),
            ..LRow::new(id, "button", label)
        }
    }
    pub(super) fn toggle(id: &str, label: &str, on: bool, help: &str) -> LRow {
        LRow {
            flag: on,
            help: help.into(),
            ..LRow::new(id, "toggle", label)
        }
    }
    pub(super) fn pick(
        id: &str,
        label: &str,
        l: Vec<(String, String)>,
        now: &str,
        help: &str,
    ) -> LRow {
        let at = l.iter().position(|c| c.0 == now);
        LRow {
            text: at.map(|i| l[i].1.clone()).unwrap_or_default(),
            selected: at.map_or(-1, |i| i as i64),
            choices: l,
            help: help.into(),
            ..LRow::new(id, "choice", label)
        }
    }
    /// The notes beside the choices; none when no choice has one.
    pub(super) fn noted(mut self, notes: Vec<String>) -> LRow {
        if notes.iter().any(|n| !n.is_empty()) {
            self.notes = notes;
        }
        self
    }
    pub(super) fn slider(
        id: &str,
        label: &str,
        spec: (f64, f64, f64, f64),
        unit: &str,
        help: &str,
    ) -> LRow {
        LRow {
            num: spec.0,
            min: spec.1,
            max: spec.2,
            step: spec.3,
            unit: unit.into(),
            help: help.into(),
            ..LRow::new(id, "slider", label)
        }
    }
}

pub(super) fn ids(l: &[(&str, &str)]) -> Vec<(String, String)> {
    l.iter()
        .map(|c| (c.0.to_string(), c.1.to_string()))
        .collect()
}

/// The groups of buttons the pages list, in order: the heading's id and label, and its buttons.
const FACE: (&str, &str, &[PadButton]) = (
    "lay:s:face",
    "Face Buttons",
    &[PadButton::A, PadButton::B, PadButton::X, PadButton::Y],
);
const BUMPERS: (&str, &str, &[PadButton]) =
    ("lay:s:bumpers", "Bumpers", &[PadButton::Lb, PadButton::Rb]);
const MENU: (&str, &str, &[PadButton]) = (
    "lay:s:menu",
    "Menu Buttons",
    &[PadButton::Start, PadButton::Back],
);
const DPAD: (&str, &str, &[PadButton]) = (
    "lay:s:dpad",
    "Directional Pad",
    &[
        PadButton::Up,
        PadButton::Down,
        PadButton::Left,
        PadButton::Right,
    ],
);
const TRIGGERS: (&str, &str, &[PadButton]) = (
    "lay:s:triggers",
    "Triggers",
    &[PadButton::Lt, PadButton::Rt],
);

/// What the page is shown for.
pub(super) struct Ctx<'a> {
    /// `None`: not read yet
    pub env: Option<&'a Env>,
    pub lays: &'a Layouts,
    /// a game's stable id and name; `None`: Settings
    pub game: Option<(&'a str, &'a str)>,
    /// who: in a game, the place among the pads; in Settings, 0 is everyone and n is the nth pad
    pub player: usize,
    pub combo: &'a [PadButton],
    /// the action set edited (0: the default one) and its layer
    pub set: usize,
    pub layer: Option<usize>,
    /// the virtual menu being edited on the Virtual menus page (`None`: the list of menus)
    pub menu: Option<usize>,
    /// the layout profile the editor is bound to (`None`: the legacy slots above)
    pub profile: Option<ProfileRef>,
}

impl Ctx<'_> {
    fn pads(&self) -> &[PadEnv] {
        self.env.map_or(&[], |e| &e.pads)
    }
    /// The people the picker offers: the pad's key (empty: none) and what it says.
    pub(super) fn players(&self) -> Vec<(String, String)> {
        let pads = self.pads();
        match self.game {
            Some(_) if pads.is_empty() => vec![(String::new(), "Player 1".into())],
            Some(_) => pads
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let off = if p.on { "" } else { " (off for games)" };
                    (p.key.clone(), format!("Player {}: {}{off}", i + 1, p.name))
                })
                .collect(),
            None => std::iter::once((String::new(), "All controllers".to_string()))
                .chain(pads.iter().map(|p| (p.key.clone(), p.name.clone())))
                .collect(),
        }
    }
    /// The place of the person in the picker.
    pub(super) fn at(&self) -> usize {
        self.player.min(self.players().len().saturating_sub(1))
    }
    /// Who is edited: the slot, the pad's key and its place among the pads.
    pub(super) fn who(&self) -> (Slot, String, usize) {
        if let Some(p) = &self.profile {
            return (Slot::Profile(p.clone()), String::new(), 0);
        }
        let pads = self.pads();
        let at = self.at();
        match self.game {
            Some((id, name)) => {
                let game = |_: ()| Slot::Game {
                    id: id.into(),
                    name: name.into(),
                };
                match pads.get(at) {
                    Some(p) => (game(()), p.key.clone(), at),
                    None => (game(()), String::new(), 0),
                }
            }
            None => match at.checked_sub(1).and_then(|i| pads.get(i).map(|p| (i, p))) {
                Some((i, p)) => (Slot::Pad(p.key.clone()), p.key.clone(), i),
                None => (Slot::All, String::new(), 0),
            },
        }
    }
    /// The whole layout shown, and whether it is the person's own.
    pub(super) fn full(&self) -> (PlayerLayout, bool) {
        let (slot, key, idx) = self.who();
        shown(self.lays, &slot, &key, idx)
    }
    /// The set and layer edited, held to what the layout has.
    pub(super) fn scope(&self, full: &PlayerLayout) -> (usize, Option<usize>) {
        let set = self.set.min(full.sets.len());
        let layer = self.layer.filter(|k| *k < layers_of(full, set).len());
        (set, layer)
    }
    /// The layout as the pages show it: the buttons and sticks of the set and layer edited, and whether the
    /// layout is the person's own.
    pub(super) fn cur(&self) -> (PlayerLayout, bool) {
        let (full, own) = self.full();
        let (set, layer) = self.scope(&full);
        (scoped(&full, set, layer), own)
    }
    pub(super) fn feat(&self) -> LcoFeatures {
        self.env.map_or(LcoFeatures::NONE, |e| e.features)
    }
    pub(super) fn ed(&self, what: What) -> Ed {
        let (slot, pad_key, idx) = self.who();
        let (set, layer) = self.scope(&self.full().0);
        Ed {
            slot,
            pad_key,
            idx,
            set,
            layer,
            what,
        }
    }
    /// The pad the layout is for, if there is one.
    pub(super) fn pad(&self) -> Option<&PadEnv> {
        let (_, _, idx) = self.who();
        match self.who().0 {
            Slot::All | Slot::Profile(_) => None,
            _ => self.pads().get(idx),
        }
    }
    /// Is there a stored layout to reset?
    fn stored(&self) -> bool {
        let (slot, key, idx) = self.who();
        match slot {
            Slot::All => self.lays.global.default.is_some(),
            Slot::Profile(_) => shown(self.lays, &slot, &key, idx).0 != PlayerLayout::default(),
            _ => shown(self.lays, &slot, &key, idx).1,
        }
    }
}

fn some_key_or_mouse(l: &PlayerLayout) -> bool {
    l.buttons
        .iter()
        .any(|r| matches!(r.to, Target::Key(_) | Target::Mouse(_)))
        || matches!(
            l.left,
            StickMode::Keys { .. }
                | StickMode::Wasd(_)
                | StickMode::Arrows(_)
                | StickMode::Mouse { .. }
        )
        || matches!(
            l.right,
            StickMode::Keys { .. }
                | StickMode::Wasd(_)
                | StickMode::Arrows(_)
                | StickMode::Mouse { .. }
        )
        || l.gyro.as_ref().is_some_and(|g| g.mode == GyroMode::Mouse)
}

/// What the pages, the menu row and the refusal say when InputPlumber is not there: (title, note).
pub(super) fn no_ip_words(installed: bool) -> (&'static str, &'static str) {
    if installed {
        ("InputPlumber is off", "Start it to use controller layouts.")
    } else {
        (
            "Needs InputPlumber",
            "Install it to use controller layouts.",
        )
    }
}

/// "2 sets, 1 menu" for the Layout page's side: what a layout holds besides its base; empty when it holds nothing.
pub(super) fn parts_summary(sets: usize, menus: usize) -> String {
    let mut v = Vec::new();
    if sets > 0 {
        v.push(format!("{sets} set{}", if sets == 1 { "" } else { "s" }));
    }
    if menus > 0 {
        v.push(format!("{menus} menu{}", if menus == 1 { "" } else { "s" }));
    }
    v.join(", ")
}

/// A few lines for the side of a page that is not open: what is changed, not every row. Empty when the page
/// shows a notice instead of its rows.
pub(super) fn summary(page: Page, rows: &[LRow]) -> String {
    match page {
        Page::Layout => String::new(),
        Page::Buttons | Page::Dpad | Page::Triggers => {
            let all: Vec<&LRow> = rows.iter().filter(|r| r.id.starts_with("lay:b:")).collect();
            if all.is_empty() {
                return String::new();
            }
            let ch: Vec<String> = all
                .iter()
                .filter(|r| {
                    usize::try_from(r.selected)
                        .ok()
                        .and_then(|i| r.choices.get(i))
                        .is_some_and(|c| c.0 != "default")
                })
                .map(|r| format!("{}  {ARROW}  {}", r.label, r.text))
                .collect();
            if ch.is_empty() {
                return "All buttons default".into();
            }
            let mut t = vec![format!("{} changed", ch.len())];
            t.extend(ch.iter().take(3).cloned());
            if ch.len() > 3 {
                t.push(format!("and {} more", ch.len() - 3));
            }
            t.join("\n")
        }
        Page::Sticks => {
            let m: Vec<String> = rows
                .iter()
                .filter(|r| r.id == "lay:ls:mode" || r.id == "lay:rs:mode")
                .map(|r| {
                    let side = if r.id == "lay:ls:mode" {
                        "Left"
                    } else {
                        "Right"
                    };
                    format!("{side}: {}", r.text)
                })
                .collect();
            if m.is_empty() {
                String::new()
            } else if m.iter().all(|t| t.ends_with(": Normal")) {
                "Both sticks default".into()
            } else {
                m.join("\n")
            }
        }
        Page::Menus => {
            let n = rows.iter().filter(|r| r.id.starts_with("vm:open:")).count();
            match n {
                0 => String::new(),
                1 => "1 virtual menu".into(),
                n => format!("{n} virtual menus"),
            }
        }
        Page::Gyro => {
            let at = |id: &str| rows.iter().find(|r| r.id == id).map(|r| r.text.as_str());
            match at("lay:g:mode") {
                None => String::new(),
                Some("Off") => "Gyro aiming is off".into(),
                Some(m) => format!("Gyro: {m}\nActive: {}", at("lay:g:gate").unwrap_or("")),
            }
        }
    }
}

/// The rows of a page, top to bottom.
pub(super) fn page_rows(page: Page, c: &Ctx) -> Vec<LRow> {
    let Some(env) = c.env else {
        return vec![LRow::info("lay:wait", "Looking for controllers...", "")];
    };
    if !env.ip {
        let (title, note) = no_ip_words(env.installed);
        return vec![LRow::info("lay:noip", title, note)];
    }
    if page == Page::Gyro && !env.gyro_methods {
        return vec![LRow::info(
            "lay:nogyro",
            "Needs the patched InputPlumber",
            "Its gyro support is missing.",
        )];
    }
    let mut l = vec![];
    let (slot, _, _) = c.who();
    let (full, own) = c.full();
    let (cur, _) = c.cur();
    let at = c.scope(&full);
    let for_all = match &slot {
        Slot::Game { id, .. } if lco_desktop::layout::shipped(id).is_some() => {
            "the layout this app comes with"
        }
        Slot::Game { .. } => "the layout for all games",
        Slot::Profile(_) => "the stock layout",
        _ => "the layout for all controllers",
    };
    if page == Page::Layout {
        layout_head(c, &slot, own, for_all, &full, at, &mut l);
    }
    let first = l.len();
    // a page of a set or layer says which it is
    if at != (0, None)
        && matches!(
            page,
            Page::Buttons | Page::Dpad | Page::Triggers | Page::Sticks
        )
    {
        l.push(LRow::info("lay:scope", "Editing", &scope_name(&full, at)));
    }
    let wh = Where {
        full: &full,
        set: at.0,
        layer: at.1,
        feat: c.feat(),
    };
    match page {
        Page::Layout => {}
        Page::Buttons => {
            button_group(c, &cur, &wh, FACE, &mut l);
            button_group(c, &cur, &wh, BUMPERS, &mut l);
            button_group(c, &cur, &wh, MENU, &mut l);
        }
        Page::Dpad => button_group(c, &cur, &wh, DPAD, &mut l),
        Page::Triggers => button_group(c, &cur, &wh, TRIGGERS, &mut l),
        Page::Sticks => stick_rows(c, &cur, &wh, &mut l),
        Page::Gyro => {
            l.push(LRow::section("lay:s:gyro", "Gyro"));
            gyro_rows(c, &cur, &mut l);
        }
        Page::Menus => menus::menu_rows(c, &full, own, &mut l),
    }
    // the page's rows follow the layout shown; one that is not the person's own is read only
    if !own {
        for r in &mut l[first..] {
            // a menu can be opened and looked at, its rows cannot be changed
            if r.kind == "section"
                || matches!(r.id.as_str(), "vm:back" | "vm:preview")
                || r.id.starts_with("vm:open:")
            {
                continue;
            }
            r.enabled = false;
            r.inherited = true;
            r.badge = format!("From {for_all}");
        }
    }
    if matches!(page, Page::Layout | Page::Gyro) {
        if !env.gyro_methods {
            l.push(LRow::info(
                "lay:nogyro",
                "Needs the patched InputPlumber",
                "Its gyro support is missing.",
            ));
        } else if !env.motion {
            l.push(LRow::info(
                "lay:nomotion",
                "No motion sensor found",
                "Connect a pad with a gyro.",
            ));
        }
    }
    // keys and mouse buttons need the virtual keyboard and mouse the pad is given for games
    let lacks = match c.pad() {
        Some(p) => !p.mouse || !p.keyboard,
        None => env.pads.iter().any(|p| !p.mouse || !p.keyboard),
    };
    if lacks && some_key_or_mouse(&cur) {
        l.push(LRow::info(
            "lay:nokeys",
            "No keyboard or mouse for games",
            "A key or mouse target needs the pad's virtual keyboard and mouse.",
        ));
    }
    l
}

/// The top of the Layout page: who is edited, their own layout, copy and reset.
fn layout_head(
    c: &Ctx,
    slot: &Slot,
    own: bool,
    for_all: &str,
    full: &PlayerLayout,
    at: (usize, Option<usize>),
    l: &mut Vec<LRow>,
) {
    // a profile belongs to a slot, not to a pad: there is no controller to pick
    let players = c.players();
    if players.len() > 1 && !matches!(slot, Slot::Profile(_)) {
        let now = c.at().to_string();
        let choices = players
            .iter()
            .enumerate()
            .map(|(i, p)| (i.to_string(), p.1.clone()))
            .collect();
        l.push(LRow::pick(
            "lay:player",
            "Controller",
            choices,
            &now,
            "Which controller's layout you are editing.",
        ));
    }
    match slot {
        Slot::Game { .. } | Slot::Pad(_) => {
            let help = match (own, slot) {
                (true, Slot::Game { .. }) => "This game has its own layout.".to_string(),
                (true, _) => "This controller has its own layout.".to_string(),
                (false, _) => format!("It follows {for_all}."),
            };
            l.push(LRow::toggle("lay:own", "Own layout", own, &help));
            if own {
                l.push(LRow::button(
                    "lay:copy",
                    &format!("Copy {for_all}"),
                    "Replaces this layout with it.",
                ));
            }
        }
        Slot::All | Slot::Profile(_) => {}
    }
    if c.stored() {
        l.push(LRow::button(
            "lay:reset",
            "Reset this layout",
            "Back to no changes at all, or to the shared one.",
        ));
    }
    scope_rows(c, full, at, l);
}

/// "Combat set, Aim layer": what the pages after the Layout page edit.
fn scope_name(full: &PlayerLayout, at: (usize, Option<usize>)) -> String {
    let set = match at.0.checked_sub(1).and_then(|k| full.sets.get(k)) {
        Some(s) => named(&s.name, "set"),
        None => "Default set".into(),
    };
    match at.1.and_then(|k| layers_of(full, at.0).get(k)) {
        Some(ly) => format!("{set}, {}", named(&ly.name, "layer")),
        None => set,
    }
}

/// A name with what it is after it ("Driving set"), unless the name says it already ("Set 2", "Layer 1").
pub(super) fn named(name: &str, what: &str) -> String {
    let says = name
        .split_whitespace()
        .any(|w| w.eq_ignore_ascii_case(what));
    if says {
        name.to_owned()
    } else {
        format!("{name} {what}")
    }
}

/// The rows that pick the action set and the layer, and what is wrong with the sets: only for a layout that
/// uses them or an InputPlumber that can.
fn scope_rows(c: &Ctx, full: &PlayerLayout, at: (usize, Option<usize>), l: &mut Vec<LRow>) {
    let f = c.feat();
    if f.sets || !full.sets.is_empty() {
        let choices: Vec<(String, String)> = (0..full.set_count())
            .map(|i| {
                let name = match i.checked_sub(1).and_then(|k| full.sets.get(k)) {
                    Some(s) => s.name.clone(),
                    None => "Default set".into(),
                };
                (i.to_string(), name)
            })
            .collect();
        l.push(LRow::pick(
            "lay:set",
            "Action set",
            choices,
            &at.0.to_string(),
            "The set of buttons the pages after this one edit. A button can switch to another set.",
        ));
    }
    if f.layers || !layers_of(full, at.0).is_empty() {
        let mut choices = vec![("none".to_string(), "The set itself".to_string())];
        choices.extend(
            layers_of(full, at.0)
                .iter()
                .enumerate()
                .map(|(i, ly)| (i.to_string(), ly.name.clone())),
        );
        let now = at.1.map_or("none".to_string(), |k| k.to_string());
        l.push(LRow::pick(
            "lay:layer",
            "Layer",
            choices,
            &now,
            "Changes laid over the set while a button holds the layer. What it leaves out falls through.",
        ));
    }
    if full.uses_sets() {
        for (i, line) in full.info().into_iter().enumerate() {
            l.push(LRow::info(&format!("lay:info:{i}"), &line, ""));
        }
    }
}

/// A heading and the rows of its buttons.
fn button_group(
    c: &Ctx,
    cur: &PlayerLayout,
    wh: &Where,
    g: (&str, &str, &[PadButton]),
    l: &mut Vec<LRow>,
) {
    l.push(LRow::section(g.0, g.1));
    let key = c.who().1;
    for b in g.2 {
        l.push(button_row(c, cur, wh, *b, &btn_name(*b, &key)));
    }
}

/// The row of one button: what it does in a game, as a choice.
fn button_row(c: &Ctx, cur: &PlayerLayout, wh: &Where, b: PadButton, label: &str) -> LRow {
    let key = c.who().1;
    let now = cur
        .buttons
        .iter()
        .find(|r| r.from == b)
        .map(|r| r.to.clone());
    let (choices, notes) = target_choices_in(b, &now, c.combo, &key, wh);
    let help = if wh.layer.is_some() {
        "What the button does while the layer is held. What it leaves out falls through to the set."
    } else if wh.set > 0 {
        "What the button does in this set. What it leaves out is as in the default set."
    } else {
        "What the button does in a game."
    };
    let mut r = LRow::pick(
        &format!("lay:b:{}", b.name()),
        label,
        choices,
        &target_id(&now),
        help,
    )
    .noted(notes);
    if c.combo.contains(&b) {
        r.enabled = false;
        r.badge = "Overlay button".into();
    }
    r
}

fn stick_rows(c: &Ctx, cur: &PlayerLayout, wh: &Where, l: &mut Vec<LRow>) {
    let raw = binds(wh.full, wh.set, wh.layer);
    // in a set or layer a stick can fall through to what is below
    let inherit = (wh.set, wh.layer) != (0, None);
    for (side, name, m, other) in [
        ("ls", "Left Joystick", &cur.left, &cur.right),
        ("rs", "Right Joystick", &cur.right, &cur.left),
    ] {
        let (sec, btn) = if side == "ls" {
            ("lay:s:left", PadButton::Ls)
        } else {
            ("lay:s:right", PadButton::Rs)
        };
        l.push(LRow::section(sec, name));
        let falls = inherit
            && raw.as_ref().is_some_and(|b| {
                if side == "ls" {
                    b.left.is_none()
                } else {
                    b.right.is_none()
                }
            });
        let mut ch = vec![];
        if inherit {
            ch.push(("inherit", "Falls through"));
        }
        ch.push(("stick", "Normal"));
        if side == "ls" {
            ch.push(("swap", "Swapped with right stick"));
        }
        ch.extend([
            ("mouse", "Moves the mouse"),
            ("wasd", "WASD keys"),
            ("arrows", "Arrow keys"),
        ]);
        if matches!(m, StickMode::Keys { .. }) {
            ch.push(("keys", "Custom keys"));
        }
        let mut r = LRow::pick(
            &format!("lay:{side}:mode"),
            "Behavior",
            ids(&ch),
            if falls { "inherit" } else { stick_id(m) },
            "What the stick does in a game.",
        );
        if side == "rs" && *other == StickMode::Swap {
            r.enabled = false;
            r.badge = "Left stick swaps too".into();
        }
        l.push(r);
        if let Some(d) = stick_dz(m) {
            l.push(LRow::slider(
                &format!("lay:{side}:dead"),
                "Dead zone",
                slider_spec(&format!("lay:{side}:dead"), cur).unwrap_or((
                    d as f64 * 100.0,
                    5.0,
                    95.0,
                    5.0,
                )),
                " %",
                "How far the stick has to go before a key is pressed.",
            ));
        }
        if stick_speed(m).is_some() {
            l.push(LRow::slider(
                &format!("lay:{side}:speed"),
                "Speed",
                slider_spec(&format!("lay:{side}:speed"), cur)
                    .unwrap_or((800.0, 100.0, 3000.0, 100.0)),
                " px/s",
                "How fast the pointer moves with the stick all the way over.",
            ));
        }
        l.push(button_row(c, cur, wh, btn, "Click"));
    }
}

fn gyro_rows(c: &Ctx, cur: &PlayerLayout, l: &mut Vec<LRow>) {
    let g = cur.gyro.clone().unwrap_or_default();
    let mode = match g.mode {
        GyroMode::Off => "off",
        GyroMode::Mouse => "mouse",
        GyroMode::Stick => "stick",
    };
    let mut m = LRow::pick(
        "lay:g:mode",
        "Gyro aiming",
        ids(&[
            ("off", "Off"),
            ("mouse", "Moves the mouse"),
            ("stick", "Moves the right stick"),
        ]),
        mode,
        "Turning the pad aims.",
    );
    if g.mode == GyroMode::Stick && cur.right != StickMode::Stick {
        m.badge = "Needs a normal right stick".into();
    }
    l.push(m);
    let gate = match g.enable {
        Gate::Always => "always",
        Gate::Hold(_) => "hold",
        Gate::Toggle(_) => "toggle",
    };
    l.push(LRow::pick(
        "lay:g:gate",
        "Active",
        ids(&[
            ("always", "Always"),
            ("hold", "While a button is held"),
            ("toggle", "A button switches it on and off"),
        ]),
        gate,
        "When the gyro aims.",
    ));
    if let Gate::Hold(b) | Gate::Toggle(b) = g.enable {
        let key = c.who().1;
        let mut list: Vec<(String, String)> = PadButton::ALL
            .into_iter()
            .filter(|x| *x != PadButton::Guide && !c.combo.contains(x))
            .map(|x| (x.name().to_string(), btn_name(x, &key)))
            .collect();
        // a stored button the list leaves out is still shown, so the picker is never blank
        if !list.iter().any(|(id, _)| id == b.name()) {
            list.push((b.name().to_string(), btn_name(b, &key)));
        }
        l.push(LRow::pick(
            "lay:g:btn",
            "Button",
            list,
            b.name(),
            "The button as the game sees it, after the changes on Buttons.",
        ));
    }
    l.push(LRow::slider(
        "lay:g:sens",
        "Sensitivity",
        slider_spec("lay:g:sens", cur).unwrap_or((1.0, 0.1, 10.0, 0.1)),
        "",
        "How far the aim moves for a turn of the pad.",
    ));
    l.push(LRow::pick(
        "lay:g:space",
        "Turning",
        ids(&[("player", "Follows the room"), ("local", "Follows the pad")]),
        match g.space {
            Space::Player => "player",
            Space::Local => "local",
        },
        "Follows the room: left and right stay level however the pad is held.",
    ));
    l.push(LRow::slider(
        "lay:g:smooth",
        "Smoothing",
        slider_spec("lay:g:smooth", cur).unwrap_or((30.0, 0.0, 200.0, 10.0)),
        " ms",
        "Averages the movement over this time. More is steadier and slower.",
    ));
    l.push(LRow::toggle(
        "lay:g:invx",
        "Flip left-right",
        g.invert_x,
        "",
    ));
    l.push(LRow::toggle("lay:g:invy", "Flip up-down", g.invert_y, ""));
}

// ---- from a row to a change

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// A slider's value, its smallest, its largest and its step.
pub(super) fn slider_spec(id: &str, cur: &PlayerLayout) -> Option<(f64, f64, f64, f64)> {
    let g = cur.gyro.clone().unwrap_or_default();
    Some(match id {
        "lay:ls:dead" => (
            round2(stick_dz(&cur.left)? as f64 * 100.0).round(),
            5.0,
            95.0,
            5.0,
        ),
        "lay:rs:dead" => (
            round2(stick_dz(&cur.right)? as f64 * 100.0).round(),
            5.0,
            95.0,
            5.0,
        ),
        "lay:ls:speed" => (stick_speed(&cur.left)? as f64, 100.0, 3000.0, 100.0),
        "lay:rs:speed" => (stick_speed(&cur.right)? as f64, 100.0, 3000.0, 100.0),
        "lay:g:sens" => (round2((g.sens as f64).clamp(0.1, 10.0)), 0.1, 10.0, 0.1),
        "lay:g:smooth" => (g.smoothing_ms.min(200) as f64, 0.0, 200.0, 10.0),
        _ => return None,
    })
}

/// A slider moved to `v`.
pub(super) fn what_slide(id: &str, v: f64, cur: &PlayerLayout) -> Option<What> {
    match id {
        "lay:ls:dead" => Some(What::Left(with_dz(&cur.left, (v / 100.0) as f32)?)),
        "lay:rs:dead" => Some(What::Right(with_dz(&cur.right, (v / 100.0) as f32)?)),
        "lay:ls:speed" => stick_speed(&cur.left).map(|_| {
            What::Left(StickMode::Mouse {
                speed_pps: v as u32,
            })
        }),
        "lay:rs:speed" => stick_speed(&cur.right).map(|_| {
            What::Right(StickMode::Mouse {
                speed_pps: v as u32,
            })
        }),
        "lay:g:sens" => Some(What::Gyro(G::Sens(v as f32))),
        "lay:g:smooth" => Some(What::Gyro(G::Smooth(v as u32))),
        _ => None,
    }
}

/// A slider one step, left (-1) or right (+1); `None` at its end.
pub(super) fn what_step(id: &str, d: f64, cur: &PlayerLayout) -> Option<What> {
    let (v, lo, hi, step) = slider_spec(id, cur)?;
    let step = if id == "lay:g:sens" {
        if (d > 0.0 && v < 2.0 - 1e-9) || (d < 0.0 && v <= 2.0 + 1e-9) {
            0.1
        } else {
            0.5
        }
    } else {
        step
    };
    let nv = round2((v + step * d.signum()).clamp(lo, hi));
    if (nv - v).abs() < 1e-9 {
        return None;
    }
    what_slide(id, nv, cur)
}

/// A choice of a row made.
pub(super) fn what_choose(id: &str, choice: &str, cur: &PlayerLayout) -> Option<What> {
    if let Some(n) = id.strip_prefix("lay:b:") {
        let from = btn_by_name(n)?;
        if let Some(m) = new_part(choice) {
            return Some(What::New(m, Some(from)));
        }
        return Some(What::Button(from, parse_target(choice)?));
    }
    Some(match id {
        "lay:ls:mode" if choice == "inherit" => What::LeftFall,
        "lay:rs:mode" if choice == "inherit" => What::RightFall,
        "lay:ls:mode" => What::Left(stick_from(choice, &cur.left)?),
        "lay:rs:mode" => What::Right(stick_from(choice, &cur.right)?),
        "lay:g:mode" => What::Gyro(G::Mode(match choice {
            "off" => GyroMode::Off,
            "mouse" => GyroMode::Mouse,
            "stick" => GyroMode::Stick,
            _ => return None,
        })),
        "lay:g:gate" => What::Gyro(G::GateKind(match choice {
            "always" => 0,
            "hold" => 1,
            "toggle" => 2,
            _ => return None,
        })),
        "lay:g:btn" => What::Gyro(G::GateBtn(btn_by_name(choice)?)),
        "lay:g:space" => What::Gyro(G::Space(match choice {
            "player" => Space::Player,
            "local" => Space::Local,
            _ => return None,
        })),
        _ => return None,
    })
}

/// A switch turned.
pub(super) fn what_flag(id: &str, on: bool) -> Option<What> {
    Some(match id {
        "lay:own" => What::Own(on),
        "lay:g:invx" => What::Gyro(G::InvX(on)),
        "lay:g:invy" => What::Gyro(G::InvY(on)),
        _ => return None,
    })
}

/// X on a row: what it was before anyone changed it.
#[cfg(test)]
pub(super) fn what_default(id: &str) -> Option<What> {
    what_default_in(id, false)
}

/// As [`what_default`]; `inherit`: in a set or layer, where a stick that is taken back falls through.
pub(super) fn what_default_in(id: &str, inherit: bool) -> Option<What> {
    if let Some(n) = id.strip_prefix("lay:b:") {
        return Some(What::Button(btn_by_name(n)?, None));
    }
    Some(match id {
        "lay:ls:mode" if inherit => What::LeftFall,
        "lay:rs:mode" if inherit => What::RightFall,
        "lay:ls:mode" => What::Left(StickMode::Stick),
        "lay:rs:mode" => What::Right(StickMode::Stick),
        "lay:g:mode" => What::Gyro(G::Mode(GyroMode::Off)),
        "lay:g:gate" => What::Gyro(G::GateKind(0)),
        "lay:g:space" => What::Gyro(G::Space(Space::Player)),
        "lay:g:sens" => What::Gyro(G::Sens(1.0)),
        "lay:g:smooth" => What::Gyro(G::Smooth(30)),
        "lay:g:invx" => What::Gyro(G::InvX(false)),
        "lay:g:invy" => What::Gyro(G::InvY(false)),
        _ => return None,
    })
}

// ---- what is there: read off the UI thread

fn motion_sensor() -> bool {
    std::fs::read_dir("/sys/class/input")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| std::fs::read_to_string(e.path().join("name")).ok())
        .any(|n| n.trim().ends_with("Motion Sensors"))
}

/// Does the InputPlumber on the bus have the gyro methods? A yes is kept: the bus is not asked again.
fn gyro_methods(path: &str) -> Option<bool> {
    static YES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if YES.load(std::sync::atomic::Ordering::Relaxed) {
        return Some(true);
    }
    let out = std::process::Command::new("busctl")
        .args([
            "--system",
            "introspect",
            "org.shadowblip.InputPlumber",
            path,
        ])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let has = String::from_utf8_lossy(&out.stdout).contains("SetGyroGate");
    if has {
        YES.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    Some(has)
}

/// Is InputPlumber installed? Files only: its program on PATH or its service file.
fn ip_installed() -> bool {
    let on_path = std::env::var_os("PATH")
        .is_some_and(|p| std::env::split_paths(&p).any(|d| d.join("inputplumber").is_file()));
    on_path
        || ["/usr/lib/systemd/system", "/etc/systemd/system"]
            .iter()
            .any(|d| {
                std::path::Path::new(d)
                    .join("inputplumber.service")
                    .exists()
            })
}

/// Blocking: for a worker thread. `demo`: the stand-in pads, and a gyro that is there.
pub(super) fn read_env(prev: Option<&Env>, demo: bool) -> Env {
    let p: Box<dyn Plumber> = if demo {
        Box::new(Fake::new(Fake::demo()))
    } else {
        inputplumber::select()
    };
    let Ok(st) = p.state() else {
        return Env {
            installed: demo || lco_desktop::fakes_required() || ip_installed(),
            ..Env::default()
        };
    };
    let types = p.all_target_types().unwrap_or_default();
    let pads = st
        .pads
        .iter()
        .map(|d| {
            let t = types.iter().find(|x| x.0 == d.path).map(|x| &x.1);
            // a pad that is off for games, or one that was not read, is not held against the layout
            let has = |k: &str| !d.on || t.is_none_or(|t| t.iter().any(|x| x == k));
            PadEnv {
                key: d.key.clone(),
                name: d.name.clone(),
                on: d.on,
                mouse: has("mouse"),
                keyboard: has("keyboard"),
                model: d.model(),
            }
        })
        .collect();
    let faked = demo || lco_desktop::fakes_required();
    let gyro = if faked {
        true
    } else {
        match st.pads.first() {
            Some(d) => gyro_methods(&d.path).unwrap_or_else(|| prev.is_none_or(|p| p.gyro_methods)),
            None => prev.is_none_or(|p| p.gyro_methods),
        }
    };
    Env {
        ip: true,
        installed: true,
        pads,
        gyro_methods: gyro,
        motion: faked || motion_sensor(),
        features: if !demo {
            inputplumber::features()
        } else if std::env::var_os("LCO_NXE_STOCK_IP").is_some() {
            // the demo can show what a stock InputPlumber looks like
            LcoFeatures::NONE
        } else {
            LcoFeatures::ALL
        },
    }
}
