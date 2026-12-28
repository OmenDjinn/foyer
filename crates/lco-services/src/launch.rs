//! Launch options: what Lutris keeps in a game's file, or (key `global`) Lutris' options for every game, which
//! are `system.yml` and the Wine runner's own file. Lutris' own helper reads and writes them; here are the pages
//! and their rows. SPDX-License-Identifier: GPL-3.0-only

use lco_core::lutris_helper::{HelperError, InheritedValue, OptionInfo, Schema};
use lco_core::mask::is_secret_name;
use serde_json::Value as Json;
use std::collections::BTreeMap;

pub mod pm;

/// the key of the options of every game
pub const GLOBAL: &str = "global";
/// what a game has on top of its Game execution page, in this order
pub const KEYS: [(&str, &str); 8] = [
    ("game", "exe"),
    ("game", "args"),
    ("game", "working_dir"),
    ("system", "prefix_command"),
    ("runner", "args"),
    ("system", "prelaunch_command"),
    ("system", "prelaunch_wait"),
    ("system", "postexit_command"),
];
/// Lutris' groups of system options, in its order
pub const GROUPS: [&str; 8] = [
    "Lutris",
    "Display",
    "Gamescope",
    "CPU",
    "Audio",
    "Input",
    "Game execution",
    "Text based games",
];
/// the Wine runner's graphics groups, the first part of the Miscellaneous page
pub const WINE_GFX: [&str; 1] = ["Graphics"];
/// the system groups kept together on the Miscellaneous page, in this order
pub const MISC_SYS: [&str; 7] = [
    "Lutris",
    "Display",
    "Gamescope",
    "CPU",
    "Audio",
    "Input",
    "Text based games",
];
/// the Wine runner's virtual desktop groups, the second part of the Miscellaneous page
pub const WINE_DESK: [&str; 2] = ["Virtual Desktop", "DPI"];
pub const DOTS: &str = "\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}";

/// An environment variable: what the file has, what it would be without the file, and what is asked for.
#[derive(Debug, Clone, PartialEq)]
pub struct Var {
    pub name: String,
    pub raw: Option<Json>,
    pub inherited: Option<String>,
    /// `runner`, `system` or `default`
    pub source: String,
    /// the value when the page was opened
    pub was: String,
    pub value: String,
    /// a 0/1 variable: a switch; the others are typed
    pub switch: bool,
    /// the global options only: the value the Wine runner's own settings give Wine games
    pub over: Option<String>,
}
impl Var {
    pub fn new(name: &str, value: &str) -> Var {
        Var {
            name: name.into(),
            raw: None,
            inherited: None,
            source: String::new(),
            was: String::new(),
            value: value.into(),
            switch: !text_like(name) && zero_one(value),
            over: None,
        }
    }
    pub fn on(&self) -> bool {
        is_on(&self.value)
    }
    pub fn changed(&self) -> bool {
        self.value != self.was
    }
    /// it is as it would be without the file
    pub fn from_above(&self) -> bool {
        self.inherited.as_deref() == Some(self.value.as_str())
            && (self.raw.is_none() || self.changed())
    }
    /// the file loses it once it is saved
    pub fn goes(&self) -> bool {
        self.raw.is_some()
            && self.changed()
            && (self.from_above() || (self.value.is_empty() && self.inherited.is_none()))
    }
    pub fn shown(&self) -> String {
        match is_secret_name(&self.name) && !self.value.is_empty() {
            true => DOTS.into(),
            false => self.value.clone(),
        }
    }
    /// Switched on or off: what it was, or what Lutris sets, if that is on or off as asked; else 1 or 0.
    pub fn flip(&mut self, on: bool) {
        let to = [Some(&self.was), self.inherited.as_ref()]
            .into_iter()
            .flatten()
            .find(|t| is_on(t) == on && !t.is_empty())
            .cloned();
        self.value = to.unwrap_or_else(|| if on { "1" } else { "0" }.into());
    }
}
pub fn is_on(t: &str) -> bool {
    !matches!(
        t.trim().to_ascii_lowercase().as_str(),
        "" | "0" | "false" | "no" | "off"
    )
}
pub fn zero_one(t: &str) -> bool {
    matches!(t.trim(), "" | "0" | "1")
}
/// a variable whose value is a text even when it is empty, 0 or 1
pub fn text_like(name: &str) -> bool {
    const NAMES: [&str; 14] = [
        "DXVK_HUD",
        "DXVK_FRAME_RATE",
        "DXVK_CONFIG",
        "VKD3D_CONFIG",
        "VKD3D_FEATURE_LEVEL",
        "WINEDLLOVERRIDES",
        "WINEDEBUG",
        "WINEPREFIX",
        "WINEARCH",
        "LD_PRELOAD",
        "MANGOHUD_CONFIG",
        "PATH",
        "LANG",
        "LC_ALL",
    ];
    const ENDS: [&str; 18] = [
        "_RATE",
        "_HUD",
        "_CONFIG",
        "_PATH",
        "_FILE",
        "_FILES",
        "_DIR",
        "_LEVEL",
        "_MSEC",
        "_NAME",
        "_OVERRIDES",
        "_SELECTION",
        "_LIMIT",
        "_FPS",
        "_PRESET",
        "_DEVICE",
        "_SIZE",
        "_ARGS",
    ];
    NAMES.contains(&name) || ENDS.iter().any(|e| name.ends_with(e))
}

pub fn text_of(v: &Json) -> String {
    match v {
        Json::Null => String::new(),
        Json::String(t) => t.clone(),
        o => o.to_string(),
    }
}
pub fn map_of(v: Option<&Json>) -> BTreeMap<String, Json> {
    let m = v.and_then(Json::as_object);
    m.map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
        .unwrap_or_default()
}

/// The variables. `over`: the global options only, what the Wine runner's own settings give Wine games.
pub fn vars(
    raw: &BTreeMap<String, Json>,
    inherited: &BTreeMap<String, InheritedValue>,
    over: &BTreeMap<String, String>,
) -> Vec<Var> {
    let mut names: Vec<&String> = raw.keys().chain(inherited.keys()).collect();
    names.sort();
    names.dedup();
    names
        .into_iter()
        .map(|name| {
            let own = raw.get(name);
            let above = inherited.get(name);
            let text = above.map(|i| text_of(&i.value));
            let was = own.map(text_of).or(text.clone()).unwrap_or_default();
            Var {
                name: name.clone(),
                raw: own.cloned(),
                switch: !text_like(name) && zero_one(&was) && text.as_deref().is_none_or(zero_one),
                inherited: text,
                source: above.map(|i| i.source.clone()).unwrap_or_default(),
                value: was.clone(),
                was,
                over: over.get(name).cloned(),
            }
        })
        .collect()
}
/// What the file is to hold. `None`: what it holds now.
pub fn env_now(l: &[Var], raw: &BTreeMap<String, Json>) -> Option<BTreeMap<String, Json>> {
    let mut m = BTreeMap::new();
    for v in l {
        let new = if !v.changed() {
            v.raw.clone()
        } else if v.from_above() || (v.value.is_empty() && v.inherited.is_none()) {
            None
        } else {
            Some(Json::String(v.value.clone()))
        };
        if let Some(x) = new {
            m.insert(v.name.clone(), x);
        }
    }
    (m != *raw).then_some(m)
}
/// `NAME=value` as it was typed; `NAME` alone is 1.
pub fn new_var(typed: &str, there: &[Var]) -> Result<(String, String), String> {
    let t = typed.trim();
    let (name, value) = match t.split_once('=') {
        Some((n, v)) => (n.trim(), v),
        None => (t, "1"),
    };
    if name.is_empty() || value.is_empty() {
        return Err("Enter it as NAME=value, or NAME alone for 1.".into());
    }
    if name.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("A name cannot hold spaces.".into());
    }
    if there.iter().any(|v| v.name == name) {
        return Err("A variable with that name exists.".into());
    }
    Ok((name.into(), value.into()))
}

/// Proton (GE-Proton, proton-cachyos) fetches the newest DLSS files when it is set
pub const DLSS_UP: &str = "PROTON_DLSS_UPGRADE";
/// dxvk-nvapi: the game's DLSS model is overridden, and by which one
pub const DLSS_OVERRIDE: &str = "DXVK_NVAPI_DRS_NGX_DLSS_SR_OVERRIDE";
pub const DLSS_MODEL: &str = "DXVK_NVAPI_DRS_NGX_DLSS_SR_OVERRIDE_RENDER_PRESET_SELECTION";
/// the models: value of `DLSS_MODEL` and label; the first leaves the game's own
pub const DLSS_MODELS: [(&str, &str); 8] = [
    ("", "As the game has it"),
    ("render_preset_latest", "The newest one"),
    ("render_preset_k", "K: DLSS 4, for Quality and DLAA"),
    ("render_preset_m", "M: DLSS 4.5, for Performance"),
    ("render_preset_l", "L: DLSS 4.5, for Ultra Performance"),
    ("render_preset_j", "J: DLSS 4, the first one"),
    ("render_preset_f", "F: DLSS 3 (CNN)"),
    ("render_preset_e", "E: DLSS 3 (CNN)"),
];

/// the value of a variable the game gets
pub fn var_on<'a>(l: &'a [Var], name: &str) -> Option<&'a str> {
    l.iter()
        .find(|v| v.name == name && !v.value.is_empty())
        .map(|v| v.value.as_str())
}
/// Sets a variable (`None`: empty, so the file loses it or empties it). One that is new here and empty goes.
pub fn var_put(l: &mut Vec<Var>, name: &str, value: Option<&str>) {
    let t = value.unwrap_or("");
    match l.iter_mut().find(|v| v.name == name) {
        Some(v) => v.value = t.into(),
        None if !t.is_empty() => {
            l.push(Var::new(name, t));
            l.sort_by(|a, b| a.name.cmp(&b.name));
        }
        None => {}
    }
    l.retain(|v| v.name != name || v.raw.is_some() || v.inherited.is_some() || !v.value.is_empty());
}
/// A variable becomes what it was; one that is new here goes.
pub fn var_back(l: &mut Vec<Var>, name: &str) {
    l.retain(|v| v.name != name || v.raw.is_some() || v.inherited.is_some());
    if let Some(v) = l.iter_mut().find(|v| v.name == name) {
        v.value = v.was.clone();
    }
}
pub fn dlss_up(l: &[Var]) -> bool {
    var_on(l, DLSS_UP).is_some_and(is_on)
}
/// Switches the upgrade; an own version (`310.2`) switched off earlier comes back.
pub fn dlss_up_set(l: &mut Vec<Var>, on: bool) {
    let v = l.iter().find(|v| v.name == DLSS_UP);
    let kept = v.and_then(|v| [&v.value, &v.was].into_iter().find(|t| is_on(t)).cloned());
    let value = kept.unwrap_or_else(|| "1".into());
    var_put(l, DLSS_UP, on.then_some(value.trim()));
}
/// The model the game gets: index in `DLSS_MODELS`, or the value as it was typed.
pub fn dlss_model(l: &[Var]) -> Result<usize, String> {
    let over = var_on(l, DLSS_OVERRIDE).is_some_and(|t| t.trim().eq_ignore_ascii_case("on"));
    let model = var_on(l, DLSS_MODEL).map(str::trim).unwrap_or("");
    match (over, model) {
        (false, _) | (true, "") => Ok(0),
        (true, m) => DLSS_MODELS
            .iter()
            .skip(1)
            .position(|x| x.0.eq_ignore_ascii_case(m))
            .map(|i| i + 1)
            .ok_or_else(|| m.to_string()),
    }
}
pub fn dlss_model_set(l: &mut Vec<Var>, i: usize) {
    let Some(m) = DLSS_MODELS.get(i) else { return };
    let (over, model) = match m.0 {
        "" => (None, None),
        m => (Some("on"), Some(m)),
    };
    var_put(l, DLSS_OVERRIDE, over);
    var_put(l, DLSS_MODEL, model);
}
pub fn dlss_changed(l: &[Var], names: &[&str]) -> bool {
    l.iter()
        .any(|v| names.contains(&v.name.as_str()) && v.changed())
}

/// shown as a row at all
pub fn usable(o: &OptionInfo) -> bool {
    o.available != Json::Bool(false)
        && o.visible != Json::Bool(false)
        && !matches!(
            o.kind.as_deref(),
            Some("mapping" | "multiple_file" | "label")
        )
}
pub fn in_keys(o: &OptionInfo) -> bool {
    KEYS.contains(&(o.section.as_str(), o.key.as_str()))
}
pub fn group_of(o: &OptionInfo) -> String {
    match o.group.as_str() {
        "" => "Other".into(),
        g => g.into(),
    }
}

/// What a write of the global options holds: the wishes at the moment it began.
#[derive(Default, Clone)]
pub struct Sent {
    pub edits: BTreeMap<(String, String), Option<Json>>,
    pub vars: BTreeMap<String, String>,
}
impl Sent {
    pub fn of(o: &Open) -> Sent {
        Sent {
            edits: o.edits.clone(),
            vars: o
                .vars
                .iter()
                .map(|v| (v.name.clone(), v.value.clone()))
                .collect(),
        }
    }
}

/// One game, or the options of every game, open.
pub struct Open {
    /// a game's key, or `GLOBAL`
    pub key: String,
    pub id: i64,
    /// the console's own name of the game
    pub game: String,
    pub schema: Schema,
    /// the id of the page shown
    pub page: String,
    /// what was changed; `None`: back to what it is without the file
    pub edits: BTreeMap<(String, String), Option<Json>>,
    pub raw: BTreeMap<String, Json>,
    pub vars: Vec<Var>,
    pub errors: BTreeMap<String, String>,
}
impl Open {
    pub fn new(key: &str, id: i64, game: String, schema: Schema, page: &str) -> Open {
        let mut o = Open {
            key: key.into(),
            id,
            game,
            schema,
            page: page.into(),
            edits: BTreeMap::new(),
            raw: BTreeMap::new(),
            vars: vec![],
            errors: BTreeMap::new(),
        };
        o.fresh();
        o
    }
    pub fn global(&self) -> bool {
        self.key == GLOBAL
    }
    pub fn fresh(&mut self) {
        let e = self.schema.option("system", "env");
        self.raw = map_of(e.and_then(|o| o.raw.as_ref()));
        let above = e.and_then(|o| o.inherited.clone()).unwrap_or_default();
        self.vars = vars(&self.raw, &above, &self.over());
        self.edits.clear();
        self.errors.clear();
    }
    /// the global options only: the variables the Wine runner's own settings give Wine games
    pub fn over(&self) -> BTreeMap<String, String> {
        let m = self.runner_system("env").and_then(Json::as_object);
        m.map(|m| m.iter().map(|(k, v)| (k.clone(), text_of(v))).collect())
            .unwrap_or_default()
    }
    /// the global options only: what the Wine runner's own settings set over a system option
    pub fn runner_system(&self, key: &str) -> Option<&Json> {
        self.schema.runner_system.as_ref()?.get(key)
    }
    pub fn env(&self) -> bool {
        self.schema.option("system", "env").is_some()
    }
    /// Lutris' system groups: its own order, then the others as they come
    pub fn groups(&self) -> Vec<String> {
        let mut l: Vec<String> = GROUPS.iter().map(|g| g.to_string()).collect();
        for o in self.schema.options.iter().filter(|o| o.section == "system") {
            let g = group_of(o);
            if !l.contains(&g) {
                l.push(g);
            }
        }
        l
    }
    /// id and label of each page that has rows: Wine (or Runner), Environment, Game execution (and
    /// any other system group of its own), DLSS, PresentMon, Miscellaneous last. A game has the same pages
    /// as the global options; what is the game's own (executable, arguments...) tops its Game execution page.
    pub fn pages(&self) -> Vec<(String, String)> {
        let wine = self.schema.runner == "wine";
        let env = self.env();
        let mut l: Vec<(String, String)> = vec![];
        let mut add = |id: &str, label: &str| l.push((id.into(), label.into()));
        match wine {
            true => add("wine", "Wine"),
            false => add("runner", "Runner"),
        }
        if env {
            add("env", "Environment");
        }
        for g in self.groups() {
            if !MISC_SYS.contains(&g.as_str()) {
                add(&format!("sys:{g}"), &g);
            }
        }
        if env && wine {
            add("dlss", "DLSS");
        }
        if env {
            add("presentmon", "PresentMon");
        }
        add("misc", "Miscellaneous");
        // the DLSS and Environment pages have rows of their own, not options
        l.retain(|p| {
            matches!(p.0.as_str(), "dlss" | "env" | "presentmon")
                || !self.page_options(&p.0).is_empty()
        });
        l
    }
    /// The Miscellaneous page: label and options of each part, in the order shown.
    pub fn misc(&self) -> Vec<(String, Vec<&OptionInfo>)> {
        let mut l: Vec<(String, Vec<&OptionInfo>)> = vec![];
        if self.schema.runner == "wine" {
            l.push(("Wine graphics".into(), self.page_options("wine-gfx")));
            l.push(("Virtual desktop".into(), self.page_options("wine-desk")));
        }
        for g in MISC_SYS {
            l.push((g.into(), self.page_options(&format!("sys:{g}"))));
        }
        l.retain(|p| !p.1.is_empty());
        l
    }
    /// a game's own options (the old Launch page): the executable and what runs around it, then the rest of
    /// the game's section. They stand on top of the Game execution page; no other page shows them. Empty for
    /// the global options.
    pub fn own_options(&self) -> Vec<&OptionInfo> {
        if self.global() {
            return vec![];
        }
        let mut l: Vec<&OptionInfo> = KEYS
            .iter()
            .filter(|k| k.0 != "runner" || self.schema.runner == "steam")
            .filter_map(|k| self.schema.option(k.0, k.1))
            .filter(|o| usable(o))
            .collect();
        l.extend(
            self.schema
                .options
                .iter()
                .filter(|o| o.section == "game" && usable(o) && !in_keys(o)),
        );
        l
    }
    /// the options of a page, in Lutris' order
    pub fn page_options(&self, page: &str) -> Vec<&OptionInfo> {
        let own = self.own_options();
        let shown = |o: &OptionInfo| own.iter().any(|x| x.section == o.section && x.key == o.key);
        let of = |section: &'static str| {
            self.schema
                .options
                .iter()
                .filter(move |o| o.section == section && usable(o))
        };
        let wine_own = |o: &OptionInfo| {
            WINE_GFX.contains(&o.group.as_str()) || WINE_DESK.contains(&o.group.as_str())
        };
        let mut l: Vec<&OptionInfo> = match page {
            "wine" => of("runner").filter(|o| !wine_own(o)).collect(),
            "wine-gfx" => of("runner")
                .filter(|o| WINE_GFX.contains(&o.group.as_str()))
                .collect(),
            "wine-desk" => of("runner")
                .filter(|o| WINE_DESK.contains(&o.group.as_str()))
                .collect(),
            "runner" => of("runner").filter(|o| !shown(o)).collect(),
            "misc" => self.misc().into_iter().flat_map(|p| p.1).collect(),
            p => match p.strip_prefix("sys:") {
                Some(g) => {
                    // a game's own options stand first on its Game execution page, then the group's rest
                    let mut l = if g == "Game execution" {
                        own.clone()
                    } else {
                        vec![]
                    };
                    l.extend(
                        of("system").filter(|o| o.key != "env" && group_of(o) == g && !shown(o)),
                    );
                    l
                }
                None => vec![],
            },
        };
        if page == "wine" {
            l.sort_by_key(|o| o.key != "version");
        }
        l
    }
    /// the Wine version is a Proton build (only those read `PROTON_` variables); `None`: not known
    pub fn proton(&self) -> Option<bool> {
        let w = self.wine()?;
        let t = self.value(w).as_ref().map(text_of)?;
        Some(t.to_lowercase().contains("proton"))
    }
    pub fn wine(&self) -> Option<&OptionInfo> {
        let o = self.schema.option("runner", "version")?;
        (self.schema.runner == "wine").then_some(o)
    }
    /// the value as it stands; `None`: what it is without the file is not known yet
    pub fn value(&self, o: &OptionInfo) -> Option<Json> {
        match self.edits.get(&(o.section.clone(), o.key.clone())) {
            Some(Some(v)) => Some(v.clone()),
            Some(None) => None,
            None => Some(o.value.clone()),
        }
    }
    pub fn find(&self, id: &str) -> Option<&OptionInfo> {
        let (section, key) = id.strip_prefix("lo:")?.split_once('.')?;
        self.schema.option(section, key)
    }
    pub fn set(&mut self, id: &str, v: Option<Json>) {
        let Some(o) = self.find(id) else { return };
        let k = (o.section.clone(), o.key.clone());
        let same = match &v {
            Some(v) => *v == o.value,
            None => o.raw.is_none(),
        };
        self.errors.remove(id);
        if same {
            self.edits.remove(&k);
        } else {
            self.edits.insert(k, v);
        }
    }
    /// What the user wants of an option: a value, or `None` for what it is without the file.
    pub fn intent(&self, k: &(String, String), e: Option<&Option<Json>>) -> Option<Json> {
        match e {
            Some(v) => v.clone(),
            None => {
                let o = self.schema.option(&k.0, &k.1)?;
                o.raw.as_ref().map(|_| o.value.clone())
            }
        }
    }
    /// What the user changed since `sent` went to the file: options (id, wish) and variables (name, wish).
    #[allow(clippy::type_complexity)]
    pub fn since(
        &self,
        sent: &Sent,
    ) -> (Vec<(String, Option<Json>)>, Vec<(String, Option<String>)>) {
        let mut opts = vec![];
        let keys: std::collections::BTreeSet<&(String, String)> =
            self.edits.keys().chain(sent.edits.keys()).collect();
        for k in keys {
            let now = self.intent(k, self.edits.get(k));
            let then = match sent.edits.get(k) {
                Some(w) => w.clone(),
                None => self.intent(k, None),
            };
            if now != then {
                opts.push((format!("lo:{}.{}", k.0, k.1), now));
            }
        }
        let mut vars = vec![];
        for v in &self.vars {
            let then = sent.vars.get(&v.name).unwrap_or(&v.was);
            if v.value != *then {
                vars.push((v.name.clone(), Some(v.value.clone())));
            }
        }
        for name in sent.vars.keys() {
            if !self.vars.iter().any(|v| v.name == *name) {
                vars.push((name.clone(), None));
            }
        }
        (opts, vars)
    }
    /// Takes over what the user changed in `from` since `sent` was written; `self` was read after it.
    pub fn carry(&mut self, from: &Open, sent: &Sent) {
        let (opts, vars) = from.since(sent);
        for (id, v) in opts {
            self.set(&id, v);
        }
        for (name, value) in vars {
            let over = self.over().get(&name).cloned();
            match (self.vars.iter_mut().find(|v| v.name == name), value) {
                (Some(v), Some(t)) => v.value = t,
                (Some(v), None) => v.value = v.inherited.clone().unwrap_or_default(),
                (None, Some(t)) if !t.is_empty() => {
                    let mut v = Var::new(&name, &t);
                    v.over = over;
                    self.vars.push(v);
                    self.vars.sort_by(|a, b| a.name.cmp(&b.name));
                }
                _ => {}
            }
        }
    }
    pub fn env_new(&self) -> Option<BTreeMap<String, Json>> {
        env_now(&self.vars, &self.raw)
    }
    pub fn dirty(&self) -> bool {
        !self.edits.is_empty() || self.vars.iter().any(Var::changed)
    }
    /// what is asked of the helper: the changes, and the variables that are new to the file
    pub fn asked(&self) -> (BTreeMap<String, BTreeMap<String, Json>>, Vec<String>) {
        let mut m: BTreeMap<String, BTreeMap<String, Json>> = BTreeMap::new();
        for ((section, key), v) in &self.edits {
            m.entry(section.clone())
                .or_default()
                .insert(key.clone(), v.clone().unwrap_or(Json::Null));
        }
        let mut new = vec![];
        if let Some(e) = self.env_new() {
            new = e
                .keys()
                .filter(|k| !self.raw.contains_key(*k))
                .cloned()
                .collect();
            let v = match e.is_empty() {
                true => Json::Null,
                false => Json::Object(e.into_iter().collect()),
            };
            m.entry("system".into())
                .or_default()
                .insert("env".into(), v);
        }
        (m, new)
    }
}
/// The choices of an option: id and label.
pub fn choices_of(o: &OptionInfo) -> Vec<(String, String)> {
    let l = o.choices.as_deref().unwrap_or_default();
    l.iter()
        .map(|c| (text_of(&c.value), c.label.clone()))
        .collect()
}
/// Lutris lets one type a value of one's own beside the listed ones.
pub fn takes_text(o: &OptionInfo) -> bool {
    matches!(
        o.kind.as_deref(),
        Some("choice_with_entry" | "choice_with_search")
    )
}
/// What the option is set to when its `i`th choice is taken.
pub fn choice_value(o: &OptionInfo, i: usize) -> Option<Json> {
    o.choices.as_ref()?.get(i).map(|c| c.value.clone())
}
/// Why the helper did not do it.
pub fn error_text(e: &HelperError, label: &dyn Fn(&str) -> String) -> String {
    match e {
        HelperError::Timeout { committing: false } => {
            "Lutris did not answer. Nothing was changed.".into()
        }
        HelperError::Timeout { .. } => "Lutris is still saving. Look again in a moment.".into(),
        HelperError::NotWritten(why) => format!("Not saved: {why}"),
        HelperError::Refused(r) => match r.code.as_str() {
            "changed-outside" => {
                "The settings changed in Lutris meanwhile. They were read again.".into()
            }
            "corrupt-config" => "Lutris' file cannot be read. Nothing was changed.".into(),
            "lutris-saving" => "Lutris is saving these settings. Try again.".into(),
            "busy-other-save" => "Another save of these settings is running. Try again.".into(),
            "verify-failed" => {
                "The change could not be confirmed. The file before it was put back.".into()
            }
            "symlinked-config" => "Lutris' file is a link. It was left as it is.".into(),
            "read-only-config" => "Lutris' file is read-only.".into(),
            "config-dir-not-writable" => "Lutris' folder cannot be written.".into(),
            "not-installed" => "This game is not installed in Lutris.".into(),
            "bad-value" => format!(
                "This value is not valid for {}.",
                label(r.key.as_deref().unwrap_or(""))
            ),
            _ => format!("Lutris' options cannot be used now: {}", e.cause()),
        },
        _ => format!("Lutris' options cannot be used now: {}", e.cause()),
    }
}
pub fn at_text(source: &str) -> &'static str {
    match source {
        "runner" => "Set by the runner's settings in Lutris.",
        "system" => "Set by the global launch options.",
        _ => "Set by Lutris.",
    }
}

/// Lutris writes its help for a window that shows some HTML.
pub fn plain(t: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    for c in t.chars() {
        match c {
            '<' => tag = true,
            '>' if tag => tag = false,
            c if !tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

#[cfg(test)]
#[path = "launch_tests.rs"]
mod tests;
