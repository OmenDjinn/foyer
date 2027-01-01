//! The settings forms and the rows of the avatar's editor: building the page, and what a row does when it is changed.
//! SPDX-License-Identifier: GPL-3.0-only
use super::layout::rows as lrows;
use super::*;
use lco_core::avatar_page::{EditRow, edit_plan};
use lco_core::form_level as fl;

/// The settings pages that list `[[param]]`s, each with the `section` that belongs to it.
const SECTIONS: [(&str, &str); 6] = [
    ("dashboard", "Dashboard"),
    ("game-page", "Game page"),
    ("attract", "Attract mode"),
    // (1.53: under the speed of everything that moves)
    ("motion", "Movement"),
    ("profile", "Profile"),
    (access::PAGE, access::SECTION),
];
/// The foot of the page About: what the licence asks a program to say about itself, whatever theme is shown. The line has room for
/// about 105 letters.
const LICENCE_SAYS: &str =
    "You may share and change Foyer under the GNU GPL 3 (gnu.org/licenses). It has no warranty.";
/// The speeds of the movement one can choose from (`Motion.scale`); 0 is off.
const MOVES: [f64; 4] = [0.0, 0.5, 1.0, 1.5];
/// The settings page a parameter stands on. A theme may name any section; one without a page of its own is on the first, so that
/// no setting is out of reach.
fn page_of(p: &toml::Table) -> &'static str {
    let section = str_of(p, "section");
    let own = SECTIONS.iter().find(|s| s.1 == section);
    own.unwrap_or(&SECTIONS[0]).0
}

/// What a page of a form tells and that cannot be chosen (Save backups: the last backup, the cloud). It is not a row: the cursor goes
/// over rows that do something, and these stand in a panel of their own (theme API 1.14: `Forms.facts-title`, `facts`, `facts-foot`).
/// The page fills it while it is built, and `form_current` sends it with the form and empties it, so every other form clears the panel.
#[derive(Default)]
pub(super) struct Told {
    pub(super) title: String,
    /// label, value, kind ("" or "bad")
    pub(super) facts: Vec<(String, String, &'static str)>,
    /// a word under them: how to do what the page cannot
    pub(super) foot: String,
}

impl Told {
    pub(super) fn fact(&mut self, label: &str, value: &str) {
        self.facts.push((label.into(), value.into(), ""));
    }
    pub(super) fn bad(&mut self, label: &str, value: &str) {
        self.facts.push((label.into(), value.into(), "bad"));
    }
}

impl Live {
    // ---- forms: the settings, and the rows of the avatar's editor
    pub(super) fn row(&self, id: &str, kind: &str, label: &str, f: &[(&str, Value)]) -> Value {
        with(
            &self.made(
                "row",
                &[
                    ("id", s(id)),
                    ("kind", s(kind)),
                    ("label", s(label)),
                    ("enabled", b(true)),
                    ("visible", b(true)),
                    ("selected", n(-1.0)),
                ],
            ),
            f,
        )
    }
    pub(super) fn choices(&self, l: &[(String, String)]) -> Value {
        rows(
            l.iter()
                .map(|(i, t)| {
                    self.made(
                        "choice",
                        &[("id", s(i)), ("label", s(t)), ("enabled", b(true))],
                    )
                })
                .collect(),
        )
    }
    /// Choices with what each of them does, said beside them.
    pub(super) fn choices_d(&self, l: &[(&str, &str, &str)]) -> Value {
        rows(
            l.iter()
                .map(|(i, t, d)| {
                    self.made(
                        "choice",
                        &[
                            ("id", s(i)),
                            ("label", s(t)),
                            ("detail", s(d)),
                            ("enabled", b(true)),
                        ],
                    )
                })
                .collect(),
        )
    }
    /// A text is asked for: who wants it, the title, the hint and what stands there first.
    pub(super) fn ask_text(self: &Rc<Live>, x: &(String, String, String, String)) {
        self.put("TextEntry", "title", s(&x.1));
        self.put("TextEntry", "hint", s(&x.2));
        let v: Vec<char> = x.3.chars().collect();
        self.type_in(
            "text-entry",
            Entry {
                owner: format!("form:{}", x.0),
                cursor: v.len(),
                value: v,
                shift: false,
                page: "alpha",
            },
        );
    }
    pub(super) fn options(&self, p: &toml::Table) -> Vec<(String, String)> {
        if str_of(p, "kind") == "color" {
            return [
                ("#00000000", "None"),
                ("#3f7fd0ff", "Blue"),
                ("#8a4fd0ff", "Violet"),
                ("#d04f6aff", "Red"),
                ("#e08a30ff", "Orange"),
                ("#4fb04fff", "Green"),
                ("#40b0b0ff", "Teal"),
            ]
            .iter()
            .map(|(a, t)| (a.to_string(), t.to_string()))
            .collect();
        }
        p.get("options")
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_table())
                    .map(|t| (str_of(t, "id"), str_of(t, "label")))
                    .collect()
            })
            .unwrap_or_default()
    }
    /// The settings page that is open: id, name and the list it stands in.
    pub(super) fn form_now(&self) -> (&'static str, &'static str, &'static str) {
        FORMS[self.form.get().min(FORMS.len() - 1)]
    }
    /// The name of a page in the list: the one about the theme says which.
    fn form_name(&self, id: &str, name: &str) -> String {
        match id {
            "about" if self.theme_id.is_some() => {
                format!("About {}", crate::manifest::name(&self.toml))
            }
            _ => name.to_string(),
        }
    }
    /// Is the page shown now the editor of the avatar?
    pub(super) fn on_avatar_form(&self) -> bool {
        self.on_form("avatar")
    }
    /// Is this page of the settings the one that is shown now?
    pub(super) fn on_form(&self, id: &str) -> bool {
        self.form_now().0 == id
            && !self.on_layout()
            && !self.on_ext()
            && !self.on_launch()
            && !self.layout_game_page()
    }
    /// A page holds others here.
    fn form_group(&self, id: &str) -> bool {
        holds(id) && !pads::is_page(id)
    }
    /// A on this page in the list goes on to the pages it holds: it has nothing else to show. One with rows of its own opens those rows,
    /// or no pad would ever get to them.
    fn form_leads(&self, id: &str) -> bool {
        self.form_group(id) && !OWN_ROWS.contains(&id)
    }
    /// The pages of a list, in their order.
    fn pages_of(&self, list: &str) -> Vec<&'static (&'static str, &'static str, &'static str)> {
        FORMS
            .iter()
            .filter(|f| f.2 == list && !pads::is_page(f.0))
            .filter(|f| f.0 != access::PAGE || self.access_there())
            .filter(|f| f.0 != theme_page::PAGE || self.theme_page_there())
            .filter(|f| self.part_listed(f.0))
            // (where there is no Steam nothing speaks of it)
            .filter(|f| f.0 != super::friends::FORM || self.trial || self.steam_here())
            .collect()
    }
    /// Where `id` of a page leads: "..": the page that holds this one's list; "x/": the first page of x; ">" and "<": the
    /// next and the one before in this list, past those that hold others.
    pub(super) fn form_target(&self, id: &str) -> Option<usize> {
        let (now, _, list) = self.form_now();
        match id {
            // (the save backups are in no list: their pages were opened by themselves)
            ".." => form_at(list).filter(|_| !matches!(list, "" | "saves")),
            ">" | "<" => {
                let l = self.pages_of(list);
                let at = l.iter().position(|f| f.0 == now)?;
                let mut i = at as i64;
                loop {
                    i += if id == ">" { 1 } else { -1 };
                    let f = l.get(usize::try_from(i).ok()?)?;
                    if !self.form_leads(f.0) {
                        return form_at(f.0);
                    }
                }
            }
            g if g.ends_with('/') => FORMS
                .iter()
                .position(|f| f.2 == &g[..g.len() - 1] && !pads::is_page(f.0)),
            "saves" => None,
            _ => form_at(id),
        }
    }
    /// The rows of a page that holds others: each of them, with what it is set to.
    fn group_rows(&self, g: &str) -> Vec<Value> {
        // 1.64: where the theme has the page "updates", this list stands behind "Versions and repair"
        if g == super::parts::LIST && !self.update_page_list() {
            return self.update_page_brief();
        }
        // the controller settings open from their own button, not from the list of pages
        let own: Vec<Value> = if g == "controllers" {
            self.pads_open_row()
                .into_iter()
                .chain([self.layouts_open_row()])
                .collect()
        } else {
            vec![]
        };
        let more = if g == super::parts::LIST {
            self.parts_list_rows()
        } else {
            vec![]
        };
        own.into_iter()
            .chain(
                FORMS
                    .iter()
                    .filter(|f| f.2 == g && !pads::is_page(f.0))
                    .filter(|f| group_lists(g, f.0))
                    .filter(|f| f.0 != theme_page::PAGE || self.theme_page_there())
                    .filter(|f| self.part_listed(f.0))
                    .flat_map(|f| {
                        let t = match g {
                            "sound" => self.sound_summary(f.0),
                            "saves" => self.saves_summary(f.0),
                            "customization" if f.0 == "intro" => self.intro_summary(),
                            "customization" if f.0 == theme_page::PAGE => self.theme_summary(),
                            "controllers" => self.layout_summary(f.0),
                            super::parts::LIST => self.parts_summary(f.0),
                            _ => String::new(),
                        };
                        // (A takes it to that page where this one was opened by itself; in the list of pages it only tells)
                        let row =
                            self.row(f.0, "info", f.1, &[("text", s(&t)), ("opens", s("page"))]);
                        let head = (f.0 == super::parts::FIRST_THEME)
                            .then(|| self.row("themes", "section", "Themes", &[]));
                        head.into_iter().chain([row])
                    }),
            )
            .chain(more)
            .collect()
    }
    /// `Forms.set-page`: the page at this index of the list.
    pub(super) fn form_set_page(self: &Rc<Live>, i: usize) {
        if self.layout_game_page() {
            self.layout_page_at(i);
            return;
        }
        let list = FORMS[self.form.get()].2;
        if let Some(f) = self.pages_of(list).get(i) {
            self.form_move(form_at(f.0).unwrap_or(0));
            self.show_form();
        }
    }
    /// The settings move to another form of their own: the controller layouts they show are those of all games, whatever
    /// game's were open before.
    fn form_move(&self, i: usize) {
        if i != self.form.get() {
            self.layout_profiles_global();
            self.form.set(i);
        }
    }
    /// `Forms.set-page-id`. On a form other than Settings, ">" and "<" go one page on or back, clamped, no wrap (1.21); Settings keeps
    /// its own answer (`form_target`: past the pages that hold others).
    pub(super) fn form_set_page_id(self: &Rc<Live>, id: &str) {
        if matches!(id, ">" | "<")
            && text(&field(&self.get("Forms", "current"), "id")) != "settings"
        {
            let cur = self.get("Forms", "current");
            let ids = items_of(&field(&cur, "page-ids"));
            let at = num(&field(&cur, "page")) as i32;
            let count = items_of(&field(&cur, "pages")).len();
            let d = if id == ">" { 1 } else { -1 };
            if let Some(i) = lco_core::ui_words::form_shift_page(at, count, d) {
                match ids.get(i) {
                    Some(p) => self.form_set_page_id(&text(p)),
                    None => self.form_set_page(i),
                }
            }
            return;
        }
        if self.layout_game_page() {
            self.layout_page(id);
        } else if self.on_ext() {
            // one page
        } else if self.on_launch() {
            self.launch_page(id);
        } else if let Some(i) = self.form_target(id) {
            self.form_move(i);
            if id == "avatar" {
                self.form_open();
            }
            self.show_form();
        }
    }
    /// The settings page with the parameters the theme in front declares itself (of several pages the one with the first of them);
    /// `None` when it declares none. NXE's stand on several pages and count as none here.
    pub(super) fn own_params_page(&self) -> Option<&'static str> {
        let params = self.list("param");
        let own = params
            .iter()
            .find(|p| self.own_params.contains(&str_of(p, "key")));
        own.map(page_of)
    }
    /// The settings of the theme that stand on this page.
    fn param_rows(&self, id: &str) -> Vec<Value> {
        let mut l = vec![];
        for p in self.list("param").iter().filter(|p| page_of(p) == id) {
            let (k, kind, v) = self.param(p);
            let label = str_of(p, "label");
            let help = ("help", s(&str_of(p, "help")));
            l.push(match kind.as_str() {
                "toggle" => self.row(&k, "toggle", &label, &[("flag", b(v == "true")), help]),
                "select" | "color" => {
                    let o = self.options(p);
                    let i = o.iter().position(|x| x.0 == v);
                    self.row(
                        &k,
                        "choice",
                        &label,
                        &[
                            ("choices", self.choices(&o)),
                            ("selected", n(i.map(|i| i as f64).unwrap_or(-1.0))),
                            ("text", s(&i.map(|i| o[i].1.clone()).unwrap_or_default())),
                            help,
                        ],
                    )
                }
                _ => self.row(&k, "text", &label, &[("text", s(&v)), help]),
            });
        }
        l
    }
    /// The settings a theme wants at the top of their page (`first`, 1.57), such as its dark mode.
    fn first_rows(&self, id: &str) -> Vec<String> {
        let first = |p: &&toml::Table| p.get("first").and_then(|v| v.as_bool()) == Some(true);
        (self.list("param").iter())
            .filter(|p| page_of(p) == id)
            .filter(first)
            .map(|p| str_of(p, "key"))
            .collect()
    }
    /// How fast everything moves.
    pub(super) fn motion_row(&self) -> Value {
        let m = self.motion();
        let at = match m {
            0.0 => 0,
            m if m < 0.9 => 1,
            m if m < 1.2 => 2,
            _ => 3,
        };
        let words = ["Off", "Twice as fast", "As designed", "Slower"];
        let ids = MOVES.map(|v| v.to_string());
        let l: Vec<_> = ids.into_iter().zip(words.map(String::from)).collect();
        self.row(
            "motion",
            "choice",
            "Movement",
            &[
                ("choices", self.choices(&l)),
                ("selected", n(at as f64)),
                ("help", s("The speed of everything that moves.")),
            ],
        )
    }
    pub(super) fn motion_choose(&self, i: usize) {
        self.keep("motion", toml::Value::Float(MOVES[i.min(3)]));
        self.tokens();
        self.gates();
    }
    pub(super) fn show_form(&self) {
        // the controller tester follows the page (queued: it starts and stops a thread and some timers)
        post(|h| h.tester_sync());
        // a page of the settings that is opening (`go`) is the one to draw, whatever is still on top
        if !self.layout.opening.get() {
            // a game's layout page keeps the form it made
            if self.layout_game_page() {
                self.layout_show();
                return;
            }
            // the settings of an extension keep the form they made
            if self.on_ext() {
                self.ext_form_show();
                return;
            }
            // the global launch options are shown in its place
            if self.launch_inline() {
                return;
            }
        }
        let (id, title, list) = self.form_now();
        // a page of the controller settings stands alone: B goes back to the one before it
        let shown: Vec<_> = if pads::is_page(id) {
            FORMS.iter().filter(|f| f.0 == id).collect()
        } else {
            self.pages_of(list)
        };
        let at = shown.iter().position(|f| f.0 == id).unwrap_or(0);
        let mut l: Vec<Value> = vec![];
        let mut dirty = false;
        let mut footer = "";
        let names: Vec<Value> = shown.iter().map(|f| s(&self.form_name(f.0, f.1))).collect();
        // what the screen goes by: a page that holds others, or one that stands in such a page
        let icons: Vec<Value> = shown
            .iter()
            .map(|f| {
                s(if !list.is_empty() && list != "avatar" {
                    "child"
                } else if self.form_leads(f.0) {
                    "group"
                } else {
                    ""
                })
            })
            .collect();
        match id {
            g if self.form_group(g) => l.extend(self.group_rows(g)),
            "sound-console" | "sound-music" | "sound-themes" | "sound-spotify" => {
                l.extend(self.sound_page(id))
            }
            "intro" => l.extend(self.intro_page()),
            theme_page::PAGE => l.extend(self.theme_rows()),
            access::PAGE => {
                l.extend(self.access_rows());
                l.extend(self.param_rows(id));
            }
            "overlay" => l.extend(self.overlay_page()),
            "captures" => l.extend(self.captures_page()),
            "downloads" => l.extend(self.downloads_page()),
            super::hidden_page::PAGE => l.extend(self.hidden_page()),
            super::lutris_page::PAGE => l.extend(self.lutris_page()),
            super::friends::FORM => l.extend(self.friends_page()),
            "nexus" => l.extend(self.nexus_page()),
            "updates-foyer" => l.extend(self.updates_page()),
            p if p.starts_with("part-") => l.extend(self.part_page(p)),
            "controller-layouts" => l.extend(self.layout_profiles_rows()),
            f if f.starts_with("controllers-") => l.extend(self.layout_rows()),
            f if pads::is_page(f) => l.extend(self.pads_rows(f)),
            "motion" => {
                l.push(self.motion_row());
                l.extend(self.param_rows(id));
                let live = self
                    .set
                    .borrow()
                    .get("avatar-moves")
                    .and_then(|v| v.as_bool())
                    != Some(false);
                l.push(self.row("avatar-moves", "toggle", "Avatars move", &[("flag", b(live)), ("help", s("Off: the avatars are still pictures. Turn it off if anything stutters or looks wrong."))]));
                // "Avatar effects" and "Avatar animation" (avatars.rs)
                l.extend(self.avatar_fx_rows());
            }
            "avatar" => {
                if let Some(v) = self.avatar.get() {
                    // with each row its choices that cannot be made now, as (sign, why); `fan`: why the top has colours
                    // that are not chosen here
                    let (form, changed, fan) = v.with(|x, now| {
                        x.with_cast(now, |c| {
                            let held = |r: &lco_avatar::cast::FormRow| -> Vec<_> {
                                (r.choices.iter())
                                    .map(|e| self.unlocks_held(c, &r.id, &e.id))
                                    .collect()
                            };
                            let form: Vec<_> =
                                c.form().into_iter().map(|r| (held(&r), r)).collect();
                            (form, c.form_changed(), self.unlocks_fan(c))
                        })
                    });
                    dirty = changed;
                    // the rows the plan works from: the form's own, then the two buttons pushed below
                    let mut shape: Vec<EditRow> = form
                        .iter()
                        .map(|(_, r)| EditRow {
                            id: &r.id,
                            kind: "choice",
                            chosen: r.chosen.map_or("", |i| &r.choices[i].id),
                            idle: fan.is_some() && self.unlocks_tee_colours(&r.id),
                        })
                        .collect();
                    shape.extend(["random", "reset"].map(|id| EditRow {
                        id,
                        kind: "button",
                        ..Default::default()
                    }));
                    let plan = edit_plan(&shape);
                    let look =
                        |id: &str| shape.iter().find(|r| r.id == id).map_or("", |r| r.chosen);
                    // why a choice would not show on the figure as it is
                    let hidden = |row: &str, choice: &str| {
                        lco_core::avatar_wear::covered(&look, row, choice).unwrap_or("")
                    };
                    for (at, (held, r)) in form.iter().enumerate() {
                        let ch: Vec<(String, String)> = r
                            .choices
                            .iter()
                            .map(|c| (c.id.clone(), c.label.clone()))
                            .collect();
                        let t = r
                            .chosen
                            .and_then(|i| ch.get(i))
                            .map(|c| c.1.clone())
                            .unwrap_or_default();
                        // `Choice.figure` (1.21): the picture of the own figure with this choice tried
                        let tries = rows(
                            ch.iter()
                                .zip(held)
                                .map(|((i, label), held)| {
                                    let open = held.is_none();
                                    let (sign, why) = (held.clone())
                                        .unwrap_or_else(|| ("", hidden(&r.id, i).to_owned()));
                                    self.made(
                                        "choice",
                                        &[
                                            ("id", s(i)),
                                            ("label", s(label)),
                                            ("enabled", b(open)),
                                            ("icon", s(sign)),
                                            ("detail", s(&why)),
                                            ("figure", s(&format!("try:{}={}", r.id, i))),
                                        ],
                                    )
                                })
                                .collect(),
                        );
                        let name = Some(plan.label[at]).filter(|x| !x.is_empty());
                        // the row of the fan T-shirt says where its colours are from: their own row is not in the grid
                        let help = match &fan {
                            Some(why) if plan.why[at].is_empty() && self.unlocks_is_top(&r.id) => {
                                why.as_str()
                            }
                            _ => plan.why[at],
                        };
                        l.push(self.row(
                            &r.id,
                            "choice",
                            name.unwrap_or(&r.label),
                            &[
                                ("choices", tries),
                                ("selected", n(r.chosen.map(|i| i as f64).unwrap_or(-1.0))),
                                ("text", s(&t)),
                                ("enabled", b(!plan.closed[at])),
                                ("help", s(help)),
                                ("swatch", b(plan.swatch[at])),
                                ("camera", s(if plan.near[at] { "near" } else { "" })),
                            ],
                        ));
                    }
                    self.avatar_edit_cards(&plan);
                    l.push(self.row("random", "button", "Surprise me", &[]));
                    l.push(self.row("reset", "button", "Start again", &[]));
                } else {
                    // no avatar host: no rows, so the editor greys the parts and starts on "Your own file"
                    self.avatar_edit_cards(&edit_plan(&[]));
                }
            }
            // another theme: what its own manifest says, and under it the program that shows it
            "about" if self.theme_id.is_some() => {
                let version = self.updates.here();
                let app = [
                    (
                        "Foyer",
                        format!("Version {version}, copyright 2026 OmenDjinn"),
                    ),
                    (
                        "Affiliation",
                        "None with Lutris or a maker of consoles".into(),
                    ),
                ];
                let app = app.into_iter().map(|(a, t)| (a.to_string(), t));
                for (label, words) in crate::manifest::about(&self.toml).into_iter().chain(app) {
                    l.push(self.row(&label, "info", &label, &[("text", s(&words))]));
                }
                footer = LICENCE_SAYS;
            }
            "about" => {
                let version = format!(
                    "Foyer {}, NXE {}",
                    self.updates.here(),
                    self.toml
                        .get("version")
                        .and_then(|v| v.as_str())
                        .unwrap_or("1.0")
                );
                for (a, t) in [
                    ("NXE", "The dashboard theme of Foyer"),
                    ("Version", version.as_str()),
                    ("Copyright", "2026 OmenDjinn"),
                    ("Games", "From your Lutris library"),
                    ("Artwork and sounds", "Made for NXE"),
                    ("Typeface", "Titillium Web, SIL Open Font License"),
                    ("Licence", "GNU GPL, version 3"),
                    ("Affiliation", "None with Microsoft, Xbox or Lutris"),
                ] {
                    l.push(self.row(a, "info", a, &[("text", s(t))]));
                }
                footer = LICENCE_SAYS;
            }
            "launch" => {
                let there = self.launch_there(launch::GLOBAL);
                let says: &[&str] = if there {
                    &[
                        "Wine, display, environment\u{2026}",
                        "For every game",
                        "A game's own go over them",
                    ]
                } else {
                    &["Lutris' helper is not set up"]
                };
                l.extend(
                    says.iter()
                        .map(|w| self.row("launch-global", "info", w, &[])),
                );
            }
            p if p.starts_with("saves-") => l.extend(self.saves_page(p)),
            _ => {
                if id == "profile" {
                    // (where another look shows it is that look's own affair)
                    let help = match &self.theme_id {
                        None => "Stands at the top right of the dashboard.",
                        Some(_) => "What the console calls you.",
                    };
                    l.push(self.row(
                        "name",
                        "text",
                        "Your name",
                        &[("text", self.get("Profile", "name")), ("help", s(help))],
                    ));
                }
                l.extend(self.param_rows(id));
                if id == "game-page" {
                    l.extend(self.key_rows());
                }
            }
        }
        // the switches stand under the other settings of their part of the page. A controller layout goes by its buttons, and the rows of
        // the controller pages come in that order already (their first row was picked from it)
        if !id.starts_with("controllers-") && !pads::is_page(id) && id != super::lutris_page::PAGE {
            l = lco_core::form_order::switches_last(l, |r| text(&field(r, "kind")));
            let first = self.first_rows(id);
            // (a stable sort: nothing else changes its place)
            l.sort_by_key(|r| !first.contains(&text(&field(r, "id"))));
        }
        // back from the page of a row: the cursor stands on it again
        if (self.form_direct("") || self.in_own_rows() || id == super::lutris_page::PAGE)
            && let Some(row) = self.under_row(id)
            && let Some(i) = l.iter().position(|r| text(&field(r, "id")) == row)
        {
            *self.pads.meta.borrow_mut() = (format!("{id}/{row}"), i as i64);
        }
        self.form_current(self.made(
            "form",
            &[
                ("id", s("settings")),
                (
                    "title",
                    s(match list {
                        _ if pads::is_page(id) => title,
                        "" => "Settings",
                        _ => FORMS.iter().find(|f| f.0 == list).map_or(title, |f| f.1),
                    }),
                ),
                ("footer", s(footer)),
                ("pages", rows(names)),
                ("page", n(at as f64)),
                ("page-ids", rows(shown.iter().map(|f| s(f.0)).collect())),
                ("page-icons", rows(icons)),
                ("rows", rows(l)),
                ("dirty", b(dirty)),
            ],
        ));
    }
    /// Publishes the form the page shows. The theme keeps the settings and the controller layout on two pages of one route and swaps them by
    /// the form alone (theme.slint `layout-form`): no place changes, so Nav.action still says how the route was reached, and the page that
    /// comes would wait for a departure that never plays (750 ms of bare backdrop). A form change that swaps the page says "replace": the
    /// page stands at once. A route change that follows (go, back) sets the action anew.
    pub(super) fn form_current(&self, form: Value) {
        let none = &Value::Void;
        let blank = self.blank.get("choice").unwrap_or(none);
        let form = form_worded(form, blank);
        let style = text(&field(&form, "style"));
        let form = with(
            &form,
            &[
                ("direct", b(self.form_direct(&style))),
                // 1.44: the controller a theme draws beside a controller layout
                (
                    "pad-model",
                    s(&if style == "layout" {
                        self.layout_pad_model()
                    } else {
                        String::new()
                    }),
                ),
            ],
        );
        let before = self.get("Forms", "current");
        let swap = layout_form(&before) != layout_form(&form);
        // the page key and start row of a controller page (empty and -1 for every other form): the API's cursor (1.14)
        let (page_key, start) = self.pads_meta();
        // where the form stands inside (1.21): the points where the screen began again at its list (settings.slint `changed form-id`,
        // `changed at-page`, `changed page-key`)
        let page = if page_key.is_empty() {
            field(&before, "page") != field(&form, "page")
        } else {
            start >= 0 && text(&self.get("Forms", "cursor-page")) != page_key
        };
        let st = self.form_state.get().after(fl::Change {
            anew: false,
            form: text(&field(&before, "id")) != text(&field(&form, "id")),
            page,
        });
        self.form_state.set(st);
        let form = self.form_levelled(&form, &st);
        let told = self.told.take();
        let facts: Vec<Value> = told
            .facts
            .iter()
            .map(|(label, value, kind)| {
                self.made(
                    "form-fact",
                    &[("label", s(label)), ("value", s(value)), ("kind", s(kind))],
                )
            })
            .collect();
        self.put("Forms", "facts-title", s(&told.title));
        self.put("Forms", "facts", rows(facts));
        self.put("Forms", "facts-foot", s(&told.foot));
        self.put(
            "Forms",
            "cursor-row",
            n(if page_key.is_empty() {
                -1.0
            } else {
                start as f64
            }),
        );
        // the row first: the page key is what the theme watches
        self.put("Forms", "cursor-page", s(&page_key));
        self.put("Forms", "current", form);
        if swap {
            self.put("Nav", "action", s("replace"));
        }
    }
    /// `Form.direct` (1.21): the form stands on a page of its own: its place has params (a Settings page, a game's id), and it is not the global launch options
    /// (style "properties"). The place is the top one.
    fn form_direct(&self, style: &str) -> bool {
        let top = self.top();
        !top.params.is_empty() && style != "properties"
    }
    /// The place changed: the form that stands now is told whether it is direct (`form_current` set it with the place of that moment, and
    /// `go` shows the form before the place is pushed), and where it stands inside (`fresh`: the screen of the settings or the properties
    /// comes anew, so it stands on its list). Only those fields are put again; the rows stay the model they were.
    /// A place that shows no form (B out of a Settings page to Home) leaves it as it is: the screen that is leaving still draws that form.
    pub(super) fn form_direct_sync(&self, fresh: bool) {
        if !matches!(self.top().route.as_str(), "settings" | "properties") {
            return;
        }
        if fresh {
            let st = self.form_state.get().after(fl::Change {
                anew: true,
                ..fl::Change::default()
            });
            self.form_state.set(st);
        }
        self.form_level_put();
    }
    /// `Form.pad-model` of the controller layout that is shown, put again when another pad is in use (1.44).
    pub(super) fn form_pad_put(&self) {
        let cur = self.get("Forms", "current");
        if text(&field(&cur, "style")) != "layout" {
            return;
        }
        let model = self.layout_pad_model();
        if text(&field(&cur, "pad-model")) != model {
            self.put("Forms", "current", with(&cur, &[("pad-model", s(&model))]));
        }
    }
    /// `Form.direct`, `level`, `sub-row` and `own-back` of the form that is shown, put again when one of them changed (the rows and
    /// pages stay the same model).
    pub(super) fn form_level_put(&self) {
        let cur = self.get("Forms", "current");
        if !matches!(cur, Value::Struct(_)) {
            return;
        }
        let want = with(
            &cur,
            &[("direct", b(self.form_direct(&text(&field(&cur, "style")))))],
        );
        let want = self.form_levelled(&want, &self.form_state.get());
        if ["direct", "level", "sub-row", "own-back"]
            .iter()
            .any(|k| field(&cur, k) != field(&want, k))
        {
            self.put("Forms", "current", want);
        }
    }
    /// The form with `level`, `sub-row` and `own-back` (1.21) written for where it stands. A form the layout page draws has none.
    fn form_levelled(&self, form: &Value, st: &fl::State) -> Value {
        if text(&field(form, "style")) == "layout" {
            return with(
                form,
                &[
                    ("level", s("")),
                    ("sub-row", n(-1.0)),
                    ("own-back", b(false)),
                ],
            );
        }
        self.form_shape(form, |sh| {
            with(
                form,
                &[
                    ("level", s(fl::level(sh, st).word())),
                    ("sub-row", n(fl::sub_row(sh, st) as f64)),
                    ("own-back", b(fl::own_back(sh, st))),
                ],
            )
        })
    }
    /// What the drill-down rules read of a form.
    fn form_shape<R>(&self, form: &Value, f: impl FnOnce(&fl::Shape) -> R) -> R {
        let rows_v = items_of(&field(form, "rows"));
        let strs =
            |k: &str| -> Vec<String> { items_of(&field(form, k)).iter().map(text).collect() };
        let (page_ids, icons) = (strs("page-ids"), strs("page-icons"));
        let words: Vec<[String; 4]> = rows_v
            .iter()
            .map(|r| ["id", "kind", "opens", "placeholder"].map(|k| text(&field(r, k))))
            .collect();
        let pair_ids: Vec<Vec<String>> = rows_v
            .iter()
            .map(|r| {
                items_of(&field(r, "pairs"))
                    .iter()
                    .map(|p| text(&field(p, "id")))
                    .collect()
            })
            .collect();
        let yes = |v: &Value, k: &str| field(v, k) == Value::Bool(true);
        let rows: Vec<fl::Row> = rows_v
            .iter()
            .enumerate()
            .map(|(i, r)| fl::Row {
                id: &words[i][0],
                kind: &words[i][1],
                opens: &words[i][2],
                placeholder: &words[i][3],
                enabled: yes(r, "enabled"),
                flag: yes(r, "flag"),
                unset: yes(r, "unset"),
                selected: num(&field(r, "selected")) as i32,
                choices: items_of(&field(r, "choices")).len(),
                pairs: pair_ids[i].iter().map(String::as_str).collect(),
            })
            .collect();
        let shape = fl::Shape {
            rows,
            pages: items_of(&field(form, "pages")).len(),
            page: num(&field(form, "page")) as i32,
            page_ids: page_ids.iter().map(String::as_str).collect(),
            page_icons: icons.iter().map(String::as_str).collect(),
            direct: yes(form, "direct"),
            nested: yes(form, "nested"),
            props: fl::is_props(&self.top().route, &text(&field(form, "style"))),
            can_save: yes(form, "can-save"),
        };
        f(&shape)
    }
    /// `Forms.press(i)` (1.21): A on list index `i`. Returns where the cursor goes, -1 when it stays.
    pub(super) fn form_press(self: &Rc<Live>, i: i32) -> i32 {
        let cur = self.get("Forms", "current");
        if !matches!(cur, Value::Struct(_)) || layout_form(&cur) || i < 0 {
            return -1;
        }
        // 1.64: "Updates" is a page of its own where the theme has one
        if text(&field(&cur, "level")) == "pages"
            && self.update_page_there()
            && (items_of(&field(&cur, "page-ids")).get(i as usize))
                .is_some_and(|p| text(p) == super::parts::LIST)
        {
            self.accept();
            self.go("home", "", super::update_page::PAGE);
            return -1;
        }
        let was = self.form_state.get();
        let mut st = was;
        let out = self.form_shape(&cur, |sh| fl::press(sh, &mut st, i as usize));
        self.form_state.set(st);
        // gone in from the list: the rows begin at the top, not where a page was opened from before
        if st.in_page && !was.in_page {
            self.under_row_gone();
        }
        self.form_ran(out)
    }
    /// `Forms.back()` (1.21): B inside the form, one level up. Returns where the cursor goes, -1 when it stays.
    pub(super) fn form_back(self: &Rc<Live>) -> i32 {
        let cur = self.get("Forms", "current");
        if !matches!(cur, Value::Struct(_)) || layout_form(&cur) {
            return -1;
        }
        let mut st = self.form_state.get();
        let out = self.form_shape(&cur, |sh| fl::back(sh, &mut st));
        self.form_state.set(st);
        self.form_ran(out)
    }
    /// `Forms.nudge(i, d)` (1.21): Left or Right on list index `i`.
    pub(super) fn form_nudge(self: &Rc<Live>, i: i32, d: i32) {
        let cur = self.get("Forms", "current");
        // only the rows level turns a row: the level the form already carries says so before its rows are read
        if !matches!(cur, Value::Struct(_)) || text(&field(&cur, "level")) != "rows" || i < 0 {
            return;
        }
        let st = self.form_state.get();
        if let Some(a) = self.form_shape(&cur, |sh| fl::nudge(sh, &st, i as usize, d)) {
            self.form_act(a);
        }
    }
    /// `Forms.look(i)` (1.21): the cursor stands on list index `i`.
    pub(super) fn form_look(self: &Rc<Live>, i: i32) {
        // 1.26: the Calibration page marks the stick of the row under the cursor
        self.pads_look(i);
        let cur = self.get("Forms", "current");
        // only the list of pages shows the page under the cursor (every cursor step calls this)
        if !matches!(cur, Value::Struct(_)) || text(&field(&cur, "level")) != "pages" || i < 0 {
            return;
        }
        let st = self.form_state.get();
        if let Some(a) = self.form_shape(&cur, |sh| fl::look(sh, &st, i as usize)) {
            self.form_act(a);
        }
    }
    /// Runs what a key's answer names, tells the form where it stands now, and says where the cursor goes.
    fn form_ran(self: &Rc<Live>, out: fl::Outcome) -> i32 {
        if let Some(a) = out.act {
            self.form_act(a);
        }
        self.form_level_put();
        match out.jump {
            fl::Jump::None => -1,
            fl::Jump::To(k) => k as i32,
            fl::Jump::OpenPage => num(&field(&self.get("Forms", "current"), "page")) as i32,
        }
    }
    /// One act of the drill-down rules, through the function the API callback of the same name calls.
    fn form_act(self: &Rc<Live>, a: fl::Act) {
        match a {
            fl::Act::SetPageId(id) => self.form_set_page_id(&id),
            fl::Act::SetPage(i) => self.form_set_page(i),
            fl::Act::Activate(id) => self.form_pressed(&id),
            fl::Act::Save => self.form_save(),
            // NXE has no rows of pairs (the environment variables are rows of text): the callbacks are its "not in NXE yet" stubs
            fl::Act::EditPair { .. } | fl::Act::AddPair(_) => {
                tracing::debug!("Forms.edit-pair / add-pair: not in NXE yet")
            }
            fl::Act::ToggleChoice { owner, choice } => {
                self.sound("list-click");
                self.saves_check(&owner, choice);
                self.show_form();
            }
            fl::Act::Choose { owner, choice } => self.form_take(&owner, choice),
            fl::Act::SetFlag { id, on } => {
                self.accept();
                self.form_set(&id, if on { "true" } else { "false" });
            }
            fl::Act::Step { id, d } => self.form_step(&id, d as f64),
        }
    }
    /// `Forms.save`.
    pub(super) fn form_save(self: &Rc<Live>) {
        if self.on_layout() {
            return;
        }
        // the launch options and the settings of an extension write themselves: there is no Save
        if self.on_launch() || self.on_ext() {
            return;
        }
        self.accept();
        if let Some(v) = self.avatar.get() {
            v.with(|x, now| {
                x.with_cast(now, |c| {
                    c.form_save();
                    c.form_close();
                })
            });
        }
        self.show_form();
    }
    pub(super) fn form_open(&self) {
        // the editor opens with every figure's expression at the first (the theme's own count did so)
        self.faces.borrow_mut().clear();
        self.unlocks_check();
        if let Some(v) = self.avatar.get() {
            v.with(|x, now| x.with_cast(now, |c| c.form_open()));
        }
    }
    pub(super) fn form_close(&self) {
        if let Some(v) = self.avatar.get() {
            v.with(|x, now| x.with_cast(now, |c| c.form_close()));
        }
    }
    pub(super) fn form_set(self: &Rc<Live>, id: &str, v: &str) {
        if self.pads_set(id, v == "true") || self.layout_profiles_flag(id, v == "true") {
            return;
        }
        if self.on_layout() {
            self.layout_flag(id, v == "true");
            return;
        }
        if self.on_ext() {
            self.ext_flag(id, v == "true");
            return;
        }
        if self.on_launch() {
            self.launch_flag(id, v == "true");
            return;
        }
        match id {
            "music" => {
                self.keep(id, toml::Value::Boolean(v == "true"));
                self.gates();
                self.music_play();
            }
            "game-themes" | "game-themes-online" => {
                self.keep(id, toml::Value::Boolean(v == "true"));
                self.music_play();
            }
            "in-game-overlay" => self.in_game_flag(v == "true"),
            "steam-memory" => self.reclaim_flag(v == "true"),
            "steam-lean" => self.lean_flag(v == "true"),
            "steam-hidden" => self.hidden_flag(v == "true"),
            _ if self.lutris_flag(id, v == "true") => {}
            _ if self.friends_setting(id, v == "true") => {}
            "share-recording" | "share-mic" => self.captures_flag(id, v == "true"),
            "nexus-adult" => self.nexus_adult_flag(v == "true"),
            "game-themes-trailer" => {
                self.keep(id, toml::Value::Boolean(v == "true"));
                self.tunes_anew();
            }
            _ if id.starts_with("ludu-") => {}
            "sounds" | "avatar-moves" => {
                self.keep(id, toml::Value::Boolean(v == "true"));
                self.gates();
            }
            _ if id.starts_with("saves-") => {
                self.saves_flag(id, v == "true");
            }
            "updates-auto" => self.updates_auto(v == "true"),
            _ if self.parts_auto(id, v == "true") => {}
            _ if self.intro_flag(id, v == "true") => {}
            _ => self.set_param(id, v),
        }
        self.show_form();
    }
    /// A choice of a row was taken: it is heard, and set. (A theme says itself whether it can come.)
    pub(super) fn form_take(self: &Rc<Live>, id: &str, i: usize) {
        if self.avatar_refused(id, i) {
            return;
        }
        if !self.on_form(theme_page::PAGE) {
            self.accept();
        }
        self.form_choose(id, i);
    }
    pub(super) fn form_choose(self: &Rc<Live>, id: &str, i: usize) {
        if self.layout_profiles_choose(id, i) {
            return;
        }
        if self.pads_choose(id, i) {
            return;
        }
        if self.on_layout() {
            self.layout_choose(id, i);
            return;
        }
        if self.on_ext() {
            self.ext_choose(id, i);
            return;
        }
        if self.on_launch() {
            self.launch_choose(id, i);
            return;
        }
        match FORMS[self.form.get()].0 {
            "avatar" => {
                if let Some(v) = self.avatar.get() {
                    v.with(|x, now| {
                        x.with_cast(now, |c| {
                            let ch = c
                                .form()
                                .into_iter()
                                .find(|r| r.id == id)
                                .and_then(|r| r.choices.get(i).map(|e| e.id.clone()));
                            if let Some(ch) = ch
                                && !self.avatar_refuses(c, id, &ch)
                            {
                                c.form_set(id, &ch);
                            }
                        })
                    });
                }
            }
            f if f.starts_with("saves") => {
                self.saves_choose(id, i);
            }
            f if f.starts_with("sound-") => self.sound_choose(id, i),
            "captures" => self.captures_choose(id, i),
            "downloads" => self.downloads_choose(id, i),
            "overlay" if id == "overlay-button" => self.overlay_choose(i),
            "overlay" if id == "home-button" => self.home_choose(i),
            "overlay" if id == "game-while-away" => self.away_choose(i),
            "overlay" if id == "game-while-away-game" => self.away_game_choose(i),
            "intro" => self.intro_choose_row(id, i),
            theme_page::PAGE => self.theme_choose(i),
            "motion" if id == "avatar-effects" || id == "avatar-rate" => {
                self.avatar_fx_choose(id, i)
            }
            "motion" if id == "motion" => self.motion_choose(i),
            access::PAGE if self.access_choose(id, i) => {}
            super::friends::FORM if self.friends_choose(id, i) => {}
            _ => {
                if let Some(p) = self.list("param").iter().find(|p| str_of(p, "key") == id)
                    && let Some(o) = self.options(p).get(i)
                {
                    self.set_param(id, &o.0);
                }
            }
        }
        self.show_form();
    }
    pub(super) fn form_step(self: &Rc<Live>, id: &str, d: f64) {
        // the choices of the pad pages step through form_choose below; no other row of them steps
        if self.pads_step(id, d) {
            return;
        }
        if self.on_layout() && self.layout_step(id, d) {
            return;
        }
        if self.on_ext() {
            self.ext_step(id, d);
            return;
        }
        if self.on_launch() && self.launch_step(id, d) {
            return;
        }
        // a row that opens what can be done with it: left and right do nothing there. Nor do they start the console with another theme
        if id.starts_with("ludu-") || self.on_form(theme_page::PAGE) {
            return;
        }
        if matches!(id, "saves-full" | "saves-small" | "saves-level") {
            self.saves_step(id, d);
            self.show_form();
            return;
        }
        if id == "volume" {
            let v = (self.volume() + 5.0 * d).clamp(0.0, 100.0);
            self.keep("volume", toml::Value::Integer(v as i64));
            self.sound("list-click");
            self.show_form();
            return;
        }
        if id == "music-volume" {
            let v = (self.music_volume() + 5 * d as i64).clamp(0, 100);
            self.keep(id, toml::Value::Integer(v));
            self.music_play();
            self.sound("list-click");
            self.show_form();
            return;
        }
        if let Value::Model(m) = field(&self.get("Forms", "current"), "rows")
            && let Some(r) = m.iter().find(|r| text(&field(r, "id")) == id)
            && let Value::Model(c) = field(&r, "choices")
        {
            let on = self.on_avatar_form();
            // something else hides the whole row
            if on && field(&r, "enabled") != b(true) {
                self.sound("error");
                return;
            }
            // in the editor past what has yet to be earned; the row that opens the keyboard is no value
            let open: Vec<bool> = (c.iter())
                .map(|e| !on || field(&e, "enabled") == b(true))
                .zip(c.iter().map(|e| text(&field(&e, "id")) != launch::OTHER))
                .map(|(open, value)| open && value)
                .collect();
            let at = num(&field(&r, "selected")) as i64;
            if let Some(i) = super::unlocks::next_open(at, d as i64, &open) {
                self.sound("list-click");
                self.form_choose(id, i);
            } else if !open.is_empty() {
                self.sound("error");
            }
        }
    }
    /// `Forms.activate` as the theme sends it: what A sounds like, and what the row does.
    pub(super) fn form_pressed(self: &Rc<Live>, id: &str) {
        // (a theme of its own may have said already that another list comes, or the way back out of it)
        if !self.theme_said() {
            self.accept();
        }
        self.form_activate(id);
    }
    /// The rows of such a page are shown, not the list of pages.
    fn in_own_rows(&self) -> bool {
        OWN_ROWS.contains(&self.form_now().0) && self.form_state.get().in_page
    }
    /// A on a row that stands for a page (`FormRow.opens` "page"): that page opens on top of the one that holds it.
    fn group_press(self: &Rc<Live>, id: &str) -> bool {
        let group = self.form_now().0;
        if self.top().route != "settings"
            || !(self.form_direct("") || self.in_own_rows())
            || !self.form_group(group)
            || !group_lists(group, id)
            || !self.pages_of(group).iter().any(|f| f.0 == id)
        {
            return false;
        }
        self.under_row_left(group, id);
        self.go("settings", id, "");
        true
    }
    pub(super) fn form_activate(self: &Rc<Live>, id: &str) {
        if self.group_press(id) {
            return;
        }
        if self.form_now().0 == "controllers" && matches!(id, "pads" | "controller-layouts") {
            // B comes back to this row
            self.under_row_left("controllers", id);
        }
        if id == "controller-layouts" && self.form_now().0 == "controllers" {
            self.layout_profiles_open_global();
            return;
        }
        if self.pads_press(id) {
            return;
        }
        if self.on_layout() {
            self.layout_press(id);
            return;
        }
        if self.on_ext() {
            self.ext_press(id);
            return;
        }
        if self.on_launch() {
            self.launch_press(id);
            return;
        }
        match id {
            "random" | "reset" => {
                let seed = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos() as u64)
                    .unwrap_or(1);
                if let Some(v) = self.avatar.get() {
                    v.with(|x, now| {
                        x.with_cast(now, |c| {
                            if id == "random" {
                                c.form_random(seed)
                            } else {
                                c.form_reset()
                            }
                        })
                    });
                }
                self.show_form();
            }
            _ if self.saves_press(id) || self.sound_press(id) || self.intro_press(id) => {
                self.show_form()
            }
            _ if self.hidden_press(id) => {}
            _ if self.lutris_press(id) => {}
            _ if self.friends_press(id) => {}
            _ if self.updates_press(id) || self.parts_press(id) => {}
            "own-file" => {
                if let Some(v) = self.avatar.get()
                    && let Some(p) = v.may_open_folder()
                {
                    open(&p);
                    self.toast("The folder is open on your desktop.");
                }
            }
            _ => {
                if let Value::Model(m) = field(&self.get("Forms", "current"), "rows")
                    && let Some(r) = m.iter().find(|r| text(&field(r, "id")) == id)
                    && text(&field(&r, "kind")) == "text"
                {
                    let mut v: Vec<char> = text(&field(&r, "text")).chars().collect();
                    // a key is not shown: it is entered anew
                    if page::KEYS.iter().any(|k| k.0 == id) || id == "nexus-key" {
                        v.clear();
                    }
                    self.put("TextEntry", "title", field(&r, "label"));
                    self.put("TextEntry", "hint", field(&r, "help"));
                    self.type_in(
                        "text-entry",
                        Entry {
                            owner: format!("form:{id}"),
                            cursor: v.len(),
                            value: v,
                            shift: false,
                            page: "alpha",
                        },
                    );
                }
            }
        }
    }
    pub(super) fn open_folder(self: &Rc<Live>) {
        // what can be put in place of the theme's own files; NXE's folder has the trailers and the games' music in it as well
        let p = &self.mine;
        let _ = std::fs::create_dir_all(p.join("sounds"));
        if self.theme_id.is_none() {
            let _ = std::fs::create_dir_all(p.join("trailers"));
            let _ = std::fs::create_dir_all(p.join("music/games"));
        } else {
            let _ = std::fs::create_dir_all(p.join("music"));
        }
        if self.trial {
            return;
        }
        open(p);
        self.toast("The folder of your own files is open on your desktop.");
    }
}

/// The pages that hold others and have rows of their own: the buttons of the controllers, and what stands under the parts of Foyer.
const OWN_ROWS: [&str; 2] = ["controllers", super::parts::LIST];

/// Does the group page `g` list the form `id` as a row of its own? The Controllers group opens its two pages from buttons
/// ("Controller settings", "Controller layouts"), and the seven editor pages are the editor's sidebar, not rows.
fn group_lists(g: &str, id: &str) -> bool {
    g != "controllers" || !(id == "controller-layouts" || id.starts_with("controllers-"))
}

/// Whether the theme shows this form on the layout page rather than the settings page (theme.slint `layout-form`).
fn layout_form(form: &Value) -> bool {
    style_of(form) == "layout"
}

/// `Form.style` of a form that is being made (`lco_core::ui_words::form_style`).
fn style_of(form: &Value) -> &'static str {
    let first = items_of(&field(form, "page-ids"))
        .first()
        .map(text)
        .unwrap_or_default();
    lco_core::ui_words::form_style(&text(&field(form, "id")), &first)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn form(id: &str, pages: &[&str]) -> Value {
        Value::Struct(slint_interpreter::Struct::from_iter([
            ("id".to_string(), s(id)),
            (
                "page-ids".to_string(),
                rows(pages.iter().map(|p| s(p)).collect()),
            ),
        ]))
    }
    #[test]
    fn the_controllers_group_lists_no_form_of_its_own() {
        // the group's rows are its two buttons: the layouts page and the editor's seven pages are not listed again
        let listed: Vec<&str> = FORMS
            .iter()
            .filter(|f| f.2 == "controllers" && !pads::is_page(f.0))
            .filter(|f| group_lists("controllers", f.0))
            .map(|f| f.0)
            .collect();
        assert!(listed.is_empty(), "{listed:?}");
        // other groups list every child
        assert!(group_lists("sound", "controller-layouts"));
        assert!(group_lists("saves", "controllers-gyro"));
    }
    #[test]
    fn the_layout_page_shows_the_controller_layout_and_a_games_layout_and_nothing_else() {
        // the settings opened on the controller layout: the first page is the layout
        assert!(layout_form(&form(
            "settings",
            &["controllers-layout", "controllers"]
        )));
        // the settings list, the controller pages, or nothing published yet: the generic page
        assert!(!layout_form(&form("settings", &["general", "controllers"])));
        assert!(!layout_form(&form("settings", &[])));
        assert!(!layout_form(&Value::Void));
        // the layout of one game, by its key
        assert!(layout_form(&form("properties:layout:steam:1", &[])));
        assert!(!layout_form(&form("properties:1", &[])));
        assert!(!layout_form(&form("launch", &[])));
    }
    fn full(id: &str, pages: &[&str], icons: &[&str], rs: &[(&str, &str)]) -> Value {
        let rv = rs
            .iter()
            .map(|(i, k)| {
                Value::Struct(slint_interpreter::Struct::from_iter([
                    ("id".to_string(), s(i)),
                    ("kind".to_string(), s(k)),
                    ("label".to_string(), s(i)),
                ]))
            })
            .collect();
        with(
            &form(id, pages),
            &[
                ("page-icons", rows(icons.iter().map(|p| s(p)).collect())),
                ("rows", rows(rv)),
            ],
        )
    }
    fn worded(v: Value) -> Value {
        form_worded(v, &Value::Void)
    }
    /// X puts a launch option back to what stands above it; the settings of an extension have nothing above them.
    #[test]
    fn only_a_row_that_can_go_back_offers_it() {
        let can = |id: &str| {
            let form = full(id, &[], &[], &[("a", "toggle")]);
            let row = with(&items_of(&field(&form, "rows"))[0], &[("enabled", b(true))]);
            let form = worded(with(&form, &[("rows", rows(vec![row]))]));
            field(&items_of(&field(&form, "rows"))[0], "can-reset") == Value::Bool(true)
        };
        assert!(can("properties:1"));
        assert!(!can("properties:ext:my.thing"));
    }
    /// A row has its value beside the name, so a long path comes with its end; the whole of it stays in `text`.
    #[test]
    fn a_long_path_is_shown_by_its_end() {
        let path = "/mnt/games/Library/Blue Harbor/drive_c/Program Files/Blue Harbor/bin/game.exe";
        let form = full("properties:1", &[], &[], &[("exe", "path")]);
        let row = with(&items_of(&field(&form, "rows"))[0], &[("text", s(path))]);
        let form = with(&form, &[("rows", rows(vec![row]))]);
        let form = form_worded(form, &Value::Void);
        let row = &items_of(&field(&form, "rows"))[0];
        assert_eq!(
            text(&field(row, "shown")),
            "\u{2026}/Program Files/Blue Harbor/bin/game.exe"
        );
        assert_eq!(text(&field(row, "text")), path);
    }
    // the expected values come from the old theme.slint / settings.slint (commit 6c794383), not from the code
    #[test]
    fn the_style_says_how_a_form_is_drawn() {
        let st = |v: Value| text(&field(&worded(v), "style"));
        assert_eq!(
            st(full("settings", &["controllers-layout", "x"], &[], &[])),
            "layout"
        );
        assert_eq!(
            st(full("properties:layout:steam:1", &[], &[], &[])),
            "layout"
        );
        assert_eq!(st(full("properties:global", &[], &[], &[])), "properties");
        assert_eq!(st(full("settings", &["general"], &[], &[])), "");
        assert_eq!(st(full("ludusavi", &["a"], &[], &[])), "");
        assert_eq!(st(full("properties:1", &[], &[], &[])), "");
    }
    #[test]
    fn a_form_is_nested_when_the_first_page_icon_is_child() {
        let nested =
            |id: &str, icons: &[&str]| b_of(&field(&worded(full(id, &[], icons, &[])), "nested"));
        assert!(nested("settings", &["child", "gear"]));
        assert!(!nested("settings", &["gear", "child"]));
        assert!(!nested("settings", &[]));
        assert!(!nested("launch", &["child"]));
    }
    fn b_of(v: &Value) -> bool {
        matches!(v, Value::Bool(true))
    }
    #[test]
    fn the_counts_leave_out_info_readonly_and_section_rows() {
        let f = worded(full(
            "x",
            &[],
            &[],
            &[
                ("a", "toggle"),
                ("b", "info"),
                ("c", "button"),
                ("d", "section"),
                ("e", "readonly"),
                ("f", "choice"),
                ("g", "button"),
            ],
        ));
        assert_eq!(num(&field(&f, "setting-count")), 4.0);
        assert_eq!(num(&field(&f, "button-count")), 2.0);
        let only = worded(full("x", &[], &[], &[("a", "button"), ("b", "info")]));
        assert_eq!(num(&field(&only, "setting-count")), 1.0);
    }
    #[test]
    fn a_virtual_menu_is_left_by_its_back_row_and_its_rows_open_lists() {
        let open = worded(full(
            "properties:layout:steam:1",
            &[],
            &[],
            &[
                ("vm:back", "button"),
                ("vm:preview", "button"),
                ("vm:e:0:k:1", "choice"),
            ],
        ));
        assert_eq!(text(&field(&open, "up")), "vm:back");
        let o = |f: &Value, i: usize| text(&field(&items_of(&field(f, "rows"))[i], "opens"));
        assert_eq!(o(&open, 0), "rows");
        assert_eq!(o(&open, 1), "preview");
        let list = worded(full(
            "properties:layout:steam:1",
            &[],
            &[],
            &[
                ("vm:new", "button"),
                ("vm:open:0", "button"),
                ("lay:b:a", "choice"),
            ],
        ));
        assert_eq!(text(&field(&list, "up")), "");
        assert_eq!(o(&list, 0), "rows");
        assert_eq!(o(&list, 1), "rows");
        assert_ne!(o(&list, 2), "rows");
        // a plain form never says "up"
        let plain = worded(full(
            "settings",
            &["general"],
            &[],
            &[("vm:back", "button")],
        ));
        assert_eq!(text(&field(&plain, "up")), "");
    }
}

/// Every item of a model value, in order.
pub(super) fn items_of(v: &Value) -> Vec<Value> {
    match v {
        Value::Model(m) => (0..m.row_count()).filter_map(|i| m.row_data(i)).collect(),
        _ => Vec::new(),
    }
}

/// The form with the words of its rows written (`FormRow.shown`, `note`, `has-value`, `side-text`, `can-reset`, `opens`,
/// `Pair.shown`, `note`, `Form.brief` and `Form.page-glyphs`, API 1.21): every form of the console goes out through here, so no builder of a
/// form words a value itself. A long path comes with its end: a row has its value beside the name, and `FormRow.text` has all of it.
fn form_worded(form: Value, blank_choice: &Value) -> Value {
    use lco_core::ui_words as w;
    let page_ids = items_of(&field(&form, "page-ids"));
    let page = num(&field(&form, "page"));
    let organize = page >= 0.0
        && page_ids
            .get(page as usize)
            .is_some_and(|p| text(p) == "organize");
    let style = style_of(&form);
    let layout = style == "layout";
    // the settings of an extension stand on their own: there is nothing X could put one back to
    let alone = text(&field(&form, "id")).starts_with("properties:ext:");
    let old = items_of(&field(&form, "rows"));
    let brief = w::form_brief(
        old.first()
            .map(|r| text(&field(r, "default-text")))
            .as_deref(),
    );
    let done: Vec<Value> = old
        .iter()
        .map(|r| {
            let kind = text(&field(r, "kind"));
            let label = text(&field(r, "label"));
            let help = text(&field(r, "help"));
            let rtext = text(&field(r, "text"));
            let unit = text(&field(r, "unit"));
            let badge = text(&field(r, "badge"));
            let from = text(&field(r, "inherited-from"));
            let choices = items_of(&field(r, "choices"));
            let picked = num(&field(r, "selected"));
            let choice_label = (picked >= 0.0)
                .then(|| choices.get(picked as usize))
                .flatten()
                .map(|c| text(&field(c, "label")));
            let pairs: Vec<Value> = items_of(&field(r, "pairs"))
                .iter()
                .map(|p| {
                    let secret = field(p, "secret") == Value::Bool(true);
                    let inherited = field(p, "inherited") == Value::Bool(true);
                    let shown = w::pair_shown(secret, &text(&field(p, "value")));
                    let note = w::pair_note(inherited, &text(&field(p, "source")));
                    // 1.22: the key, the value shown and for an inherited pair its note
                    let line = w::pair_line(&text(&field(p, "key")), &shown, inherited, &note);
                    with(
                        p,
                        &[("shown", s(&shown)), ("note", s(&note)), ("line", s(&line))],
                    )
                })
                .collect();
            let facts = w::RowFacts {
                kind: &kind,
                label: &label,
                help: &help,
                text: &rtext,
                unit: &unit,
                num: num(&field(r, "num")),
                flag: field(r, "flag") == Value::Bool(true),
                unset: field(r, "unset") == Value::Bool(true),
                secret_set: field(r, "secret-set") == Value::Bool(true),
                choice_label: choice_label.as_deref(),
                pairs: pairs.len(),
                badge: &badge,
                inherited: field(r, "inherited") == Value::Bool(true),
                inherited_from: &from,
                enabled: field(r, "enabled") == Value::Bool(true),
                choices: choices.len(),
            };
            let row_shown = w::path_end(&w::row_shown(&facts));
            let mut fields = vec![
                ("pairs", rows(pairs.clone())),
                // 1.22: the label and what the row shows
                (
                    "head-text",
                    s(&w::form_head_text(&kind, &label, &row_shown)),
                ),
                ("shown", s(&row_shown)),
                ("note", s(&w::row_note(&facts))),
                ("has-value", b(w::row_has_value(&facts))),
                ("side-text", s(&w::row_side_text(&facts))),
                ("can-reset", b(!alone && w::row_can_reset(&facts))),
                (
                    "opens",
                    s(match text(&field(r, "opens")).as_str() {
                        "" => w::row_opens(&kind, choices.len(), organize),
                        own => own,
                    }),
                ),
            ];
            if layout {
                layout_row_worded(r, &kind, &choices, picked, blank_choice, &mut fields);
            }
            with(r, &fields)
        })
        .collect();
    // the sign before each page of Settings (`Form.page-glyphs`, 1.21); no other form has any
    let glyphs: Vec<Value> = if layout {
        // the controller layout page: the pad, the settings sign for the layout itself, the motion sign for the gyro
        page_ids
            .iter()
            .map(|p| s(lrows::page_glyph(&text(p))))
            .collect()
    } else if text(&field(&form, "id")) == "settings" {
        page_ids
            .iter()
            .map(|p| s(lco_core::sign::page_glyph(&text(p))))
            .collect()
    } else {
        Vec::new()
    };
    // how the form is drawn, whether its page list is a list of groups, and how many rows of the page are settings and buttons
    // (`Form.style`, `nested`, `setting-count` and `button-count`, 1.21)
    let nested = w::form_nested(
        &text(&field(&form, "id")),
        &items_of(&field(&form, "page-icons"))
            .first()
            .map(text)
            .unwrap_or_default(),
    );
    let kinds: Vec<String> = done.iter().map(|r| text(&field(r, "kind"))).collect();
    let (setting_count, button_count) = w::form_counts(kinds.iter().map(String::as_str));
    let mut fields = vec![
        ("brief", s(&brief)),
        ("page-glyphs", rows(glyphs)),
        ("style", s(style)),
        ("nested", b(nested)),
        ("setting-count", n(setting_count as f64)),
        ("button-count", n(button_count as f64)),
    ];
    if layout {
        // the note of a shared layout and the ring of the menu preview (`Form.note`, `Form.ring`, 1.21)
        let facts: Vec<(String, bool, String)> = done
            .iter()
            .map(|r| {
                (
                    text(&field(r, "kind")),
                    field(r, "inherited") == Value::Bool(true),
                    text(&field(r, "badge")),
                )
            })
            .collect();
        let view: Vec<(&str, bool, &str)> = facts
            .iter()
            .map(|(k, i, g)| (k.as_str(), *i, g.as_str()))
            .collect();
        fields.push(("note", s(&lrows::note(&text(&field(&form, "id")), &view))));
        let labels: Vec<String> = done
            .iter()
            .find(|r| text(&field(r, "id")) == "vm:preview")
            .map(|r| {
                items_of(&field(r, "choices"))
                    .iter()
                    .map(|c| text(&field(c, "label")))
                    .collect()
            })
            .unwrap_or_default();
        fields.push((
            "ring",
            rows(lrows::ring(&labels).iter().map(|l| s(l)).collect()),
        ));
        // the row B activates to go up out of a virtual menu (`Form.up`)
        let first = done.first().map(|r| text(&field(r, "id")));
        fields.push(("up", s(lrows::up(first.as_deref()))));
    }
    fields.push(("rows", rows(done)));
    with(&form, &fields)
}

/// The gear menu, the picker and the choices' kinds of a row of the controller layout page (`FormRow.gear`, `actions`, `picker`,
/// `together`, `own`, `plain-count`, `pad-mask`, `plain-at` and `Choice.group`, `slot`, API 1.21).
fn layout_row_worded(
    r: &Value,
    kind: &str,
    choices: &[Value],
    picked: f64,
    blank: &Value,
    fields: &mut Vec<(&'static str, Value)>,
) {
    let id = text(&field(r, "id"));
    let ids: Vec<String> = choices.iter().map(|c| text(&field(c, "id"))).collect();
    let actions = lrows::gear(
        &id,
        kind,
        field(r, "enabled") == Value::Bool(true),
        field(r, "inherited") == Value::Bool(true),
        ids.iter().any(|c| c == "none"),
    );
    fields.push(("gear", b(!actions.is_empty())));
    fields.push((
        "actions",
        rows(
            actions
                .iter()
                .map(|(i, l)| {
                    with(
                        blank,
                        &[
                            ("id", s(i)),
                            ("label", s(l)),
                            ("shown", s(l)),
                            ("enabled", b(true)),
                        ],
                    )
                })
                .collect(),
        ),
    ));
    let own = lrows::own(&id);
    let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
    let pick = lrows::pick(&own, &refs, picked as i64);
    if let Some(o) = lrows::opens(&id, kind) {
        fields.push(("opens", s(o)));
    }
    fields.push(("picker", b(lrows::picker(&id))));
    fields.push(("together", b(lrows::together(&id))));
    fields.push(("own", s(&own)));
    fields.push(("plain-count", n(pick.plain_count as f64)));
    fields.push(("pad-mask", n(pick.pad_mask as f64)));
    fields.push(("plain-at", n(pick.plain_at as f64)));
    let kinds: Vec<Value> = choices
        .iter()
        .zip(&pick.kinds)
        .map(|(c, (g, slot))| with(c, &[("group", s(g)), ("slot", n(*slot as f64))]))
        .collect();
    fields.push(("choices", rows(kinds)));
}
