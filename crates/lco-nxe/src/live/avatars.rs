//! The avatars: the host the window draws them with, what the editor reports, and the portrait of the profile.
//! SPDX-License-Identifier: GPL-3.0-only
use super::forms::items_of;
use super::*;
use lco_avatar::look::Effects;

/// settings.toml: the level the avatars are drawn at, "full" or "light" (Settings' "Avatar effects")
pub(super) const FX_EFFECTS: &str = "avatar-effects";
/// settings.toml: pictures a second of the smaller avatars, 30 or 15 (Settings' "Avatar animation")
pub(super) const FX_RATE: &str = "avatar-rate";
/// what `avatar-rate` is when the file says nothing, or nothing that can be used
pub(super) const FX_RATE_USUAL: u32 = 30;

/// What settings.toml says of the two: the level and the rate the host is told. A key that is missing, of
/// another kind or with another value is the usual one: full, 30.
pub(super) fn fx_stored(set: &toml::Table) -> (Effects, u32) {
    let effects = set
        .get(FX_EFFECTS)
        .and_then(|v| v.as_str())
        .map(Effects::parse)
        .unwrap_or_default();
    let rate = match set.get(FX_RATE) {
        Some(toml::Value::Integer(15)) => 15,
        Some(toml::Value::Float(f)) if *f == 15.0 => 15,
        _ => FX_RATE_USUAL,
    };
    (effects, rate)
}

/// One of the two rows under "Avatars move": a choice of two.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct FxRow {
    pub(super) id: &'static str,
    pub(super) label: &'static str,
    /// id and label, in the order shown
    pub(super) choices: [(&'static str, &'static str); 2],
    pub(super) selected: usize,
    pub(super) help: &'static str,
    /// may it be changed now
    pub(super) enabled: bool,
}

/// The rows "Avatar effects" and "Avatar animation" as settings.toml has them. While the avatars stand
/// still nothing is redrawn, so the rate cannot be chosen: "Avatars move" (`avatar-moves`) is off, or
/// "Movement" (`motion`) is Off, the two that `Live::gates` stops them for. The level still can (a still
/// picture is drawn at the level too: its shadow and its mirror image).
pub(super) fn fx_rows(set: &toml::Table) -> [FxRow; 2] {
    let (effects, rate) = fx_stored(set);
    let moves = set.get("avatar-moves").and_then(|v| v.as_bool()) != Some(false)
        && set.get("motion").and_then(|v| v.as_float()) != Some(0.0);
    [
        FxRow {
            id: FX_EFFECTS,
            label: "Avatar effects",
            choices: [("full", "Full"), ("light", "Light")],
            selected: usize::from(effects == Effects::Light),
            help: "Light: no hair and cloth sway, simpler shadows, fewer moving avatars at once. For slower graphics cards.",
            enabled: true,
        },
        FxRow {
            id: FX_RATE,
            label: "Avatar animation",
            choices: [("30", "30 a second"), ("15", "15 a second")],
            selected: usize::from(rate == 15),
            help: "How often the smaller avatars are redrawn. The three largest are always smooth.",
            enabled: moves,
        },
    ]
}

/// What choice `i` of one of the two rows writes into settings.toml; nothing for another row, a choice
/// the row does not have, or a row that cannot be changed now.
pub(super) fn fx_chosen(set: &toml::Table, id: &str, i: usize) -> Option<toml::Value> {
    if !fx_rows(set).iter().any(|r| r.id == id && r.enabled) {
        return None;
    }
    match (id, i) {
        (FX_EFFECTS, 0) => Some(toml::Value::String(Effects::Full.word().into())),
        (FX_EFFECTS, 1) => Some(toml::Value::String(Effects::Light.word().into())),
        (FX_RATE, 0) => Some(toml::Value::Integer(30)),
        (FX_RATE, 1) => Some(toml::Value::Integer(15)),
        _ => None,
    }
}

impl Live {
    // ---- avatars
    pub fn avatars(self: &Rc<Live>) -> Rc<AvatarHost> {
        let me = Rc::downgrade(self);
        let host = AvatarHost::new(
            self.home.join("avatars"),
            Box::new(move |t| {
                if let Some(h) = me.upgrade() {
                    h.avatar_news(t);
                }
            }),
        );
        // before a figure is drawn: the level and the rate of Settings (the crate starts at full and 15)
        let (effects, rate) = fx_stored(&self.set.borrow());
        host.tune(effects, rate);
        let a = self.table("avatar");
        let f = |k: &str, d: f32| {
            a.get(k)
                .and_then(|v| v.as_float().or(v.as_integer().map(|i| i as f64)))
                .map(|v| v as f32)
                .unwrap_or(d)
        };
        let d = Stage::default();
        let st = host.set_stage(Stage {
            fill: f("fill", d.fill),
            feet: f("feet", d.feet),
            fov: f("fov", d.fov),
            mirror: f("mirror", d.mirror),
            mirror_length: f("mirror_length", d.mirror_length),
            shadow: f("shadow", d.shadow),
            fps: f("fps", 60.0) as u32,
            ..d
        });
        self.stage.set(st);
        host.show(ME);
        let _ = self.avatar.set(host.clone());
        self.unlocks_check();
        self.gates();
        host.with(|_, _| ());
        self.portrait();
        self.avatar_cards();
        host
    }
    fn avatar_news(self: &Rc<Live>, t: Todo) {
        push(&t, &self.stage.get(), &mut |p, v| self.put("Avatar", p, v));
        // the theme's own line-up of past creations, and how many of them `Avatar.own` has (the row leaves those out)
        if let Some(p) = &t.past {
            // the same as a row of figures on the floor (the page "creations"); the bubble says when it was made.
            // Ids as the public API has them: figure:past:<n>
            let items: Vec<Value> = p
                .iter()
                .map(|e| self.panel(&format!("figure:{}", e.id), "figure", &e.label, &[]))
                .collect();
            let count = items.len();
            self.put(
                "Creations",
                "shelf",
                self.made(
                    "channel",
                    &[
                        ("id", s("creations")),
                        ("label", s("Past creations")),
                        ("kind", s("figures")),
                        ("count", n(count as f64)),
                        ("at", n(0.0)),
                        ("items", rows(items)),
                    ],
                ),
            );
            self.put("Creations", "list", list(p));
            // the last one was removed: nothing is left to stand there
            let p = self.top();
            if count == 0 && p.route == "home" && p.page == "creations" {
                self.back();
            }
        }
        if let Some((_, own)) = &t.lists {
            let made = own.iter().filter(|e| e.id.starts_with("past:")).count();
            self.put("Creations", "in-own", n(made as f64));
        }
        if t.lists.is_some() {
            self.channels();
        }
        if t.lists.is_some() || t.past.is_some() {
            self.avatar_cards();
        }
        if t.portrait || t.said.is_some() {
            self.portrait();
        }
        for m in &t.messages {
            self.toast(&format!("{}: {}", m.label, m.text));
        }
    }
    /// the picture beside the name: the head of the user's avatar (asked for once more whenever there may be another one)
    fn portrait(&self) {
        let p = self.avatar.get().and_then(|v| v.portrait());
        self.put("Profile", "has-picture", b(p.is_some()));
        if let Some(p) = p {
            self.put("Profile", "picture", Value::Image(p));
        }
    }
    pub(super) fn gates(&self) {
        let moves = self
            .set
            .borrow()
            .get("avatar-moves")
            .and_then(|v| v.as_bool())
            != Some(false);
        let idle = self.attract_on()
            || !self.focused.get()
            || self.last_input.get().elapsed() > Duration::from_secs(300);
        if let Some(v) = self.avatar.get() {
            v.gates(
                self.value("figure").as_deref() != Some("false"),
                self.motion() == 0.0 || !moves,
                !idle,
                !self.running_keys().is_empty(),
            );
        }
    }
    /// The rows "Avatar effects" and "Avatar animation" of Settings' Movement page, under "Avatars move".
    pub(super) fn avatar_fx_rows(&self) -> Vec<Value> {
        fx_rows(&self.set.borrow())
            .iter()
            .map(|r| {
                let c: Vec<(String, String)> = r
                    .choices
                    .iter()
                    .map(|(i, t)| (i.to_string(), t.to_string()))
                    .collect();
                self.row(
                    r.id,
                    "choice",
                    r.label,
                    &[
                        ("choices", self.choices(&c)),
                        ("selected", n(r.selected as f64)),
                        ("help", s(r.help)),
                        ("enabled", b(r.enabled)),
                    ],
                )
            })
            .collect()
    }
    /// A choice of one of the two rows: kept in settings.toml, and the host is told at once.
    pub(super) fn avatar_fx_choose(&self, id: &str, i: usize) {
        let v = fx_chosen(&self.set.borrow(), id, i);
        let Some(v) = v else {
            return;
        };
        self.keep(id, v);
        let (effects, rate) = fx_stored(&self.set.borrow());
        if let Some(v) = self.avatar.get() {
            v.tune(effects, rate);
        }
    }
    /// X on a past creation: asked first, it cannot be had back
    pub(super) fn forget_avatar(self: &Rc<Live>, a: &[Value]) {
        let id = a.first().map(text).unwrap_or_default();
        // the shelf's ids are figure:past:<n>
        let id = id.strip_prefix("figure:").unwrap_or(&id).to_string();
        if !id.starts_with("past:") {
            return;
        }
        *self.forgetting.borrow_mut() = id;
        self.ask(
            "avatar-forget",
            "Remove this avatar?",
            "It goes from your past creations for good. The avatar you use now stays as it is.",
            &["Remove", "Keep it"],
        );
    }
    pub(super) fn take_avatar(self: &Rc<Live>, a: &[Value]) {
        let Some(v) = self.avatar.get().cloned() else {
            return;
        };
        // the creations page passes the shelf's id (figure:past:<n>)
        let a: Vec<Value> = a
            .iter()
            .map(|x| match x {
                Value::String(t) => s(t.as_str().strip_prefix("figure:").unwrap_or(t.as_str())),
                x => x.clone(),
            })
            .collect();
        if v.called(ME, "choose", &a) == Asked::MayReplace {
            self.ask(
                "avatar",
                "Replace your avatar?",
                "You made the one you have yourself. It is kept for one step back.",
                &["Replace", "Keep mine"],
            );
        }
        self.channels();
    }
    /// `Avatar.cards` (1.21): the row of the figures page, worked out by `lco_core::avatar_page::figure_cards` from the figures, the
    /// looks the user made and the first fact of the profile. Put again only when a card changed.
    pub(super) fn avatar_cards(&self) {
        let own: Vec<(String, String)> = items_of(&self.get("Avatar", "own"))
            .iter()
            .map(|e| (text(&field(e, "id")), text(&field(e, "label"))))
            .collect();
        let in_own = num(&self.get("Creations", "in-own")).max(0.0) as usize;
        let past = items_of(&self.get("Creations", "list"));
        let first = past.first().map(|p| text(&field(p, "id")));
        let fact = self
            .facts
            .borrow()
            .first()
            .map(|f| (text(&field(f, "key")), text(&field(f, "text"))));
        let cards = lco_core::avatar_page::figure_cards(
            &own,
            in_own,
            first.as_deref(),
            past.len(),
            fact.as_ref().map(|f| (f.0.as_str(), f.1.as_str())),
        );
        if *self.figure_cards.borrow() == cards {
            return;
        }
        let made: Vec<Value> = cards
            .iter()
            .map(|c| {
                self.made(
                    "avatar-card",
                    &[
                        ("id", s(&c.id)),
                        ("kind", s(&c.kind)),
                        ("label", s(&c.label)),
                        ("line", s(&c.line)),
                        ("number", s(&c.number)),
                        ("number-key", s(&c.number_key)),
                        ("figure", s(&c.figure)),
                        ("action", s(&c.action)),
                    ],
                )
            })
            .collect();
        *self.figure_cards.borrow_mut() = cards;
        self.put("Avatar", "cards", rows(made));
    }
    /// A on a card of the figures page (`Avatar.activate-card`).
    pub(super) fn avatar_card_activate(self: &Rc<Live>, id: &str) {
        let card = self
            .figure_cards
            .borrow()
            .iter()
            .find(|c| c.id == id)
            .cloned();
        let Some(card) = card else {
            return;
        };
        // the accept sound as before: a page only when the theme has it (`Nav.open-page`), the rest always
        let page = |p: &str| {
            if self.pages().iter().any(|x| x == p) {
                self.accept();
                self.go("home", "", p);
            }
        };
        match card.action.as_str() {
            "editor" => page("editor"),
            "first" => page("first"),
            "creations" => page("creations"),
            "own-file" => {
                self.accept();
                self.form_activate("own-file")
            }
            "choose" => {
                self.accept();
                self.take_avatar(&[s(&card.id)])
            }
            _ => {}
        }
    }
    /// `Avatar.edit-cards` and `edit-start` (1.21), put when the avatar form is shown.
    pub(super) fn avatar_edit_cards(&self, plan: &lco_core::avatar_page::EditPlan) {
        let cards: Vec<Value> = plan
            .cards
            .iter()
            .map(|c| {
                self.made(
                    "avatar-edit-card",
                    &[
                        ("id", s(&c.id)),
                        ("label", s(&c.label)),
                        ("sign", s(&c.sign)),
                        ("enabled", b(c.enabled)),
                        ("action", s(&c.action)),
                        (
                            "parts",
                            rows(c.parts.iter().map(|i| n(*i as f64)).collect()),
                        ),
                        ("mirrored", b(c.mirrored)),
                    ],
                )
            })
            .collect();
        self.put("Avatar", "edit-cards", rows(cards));
        self.put("Avatar", "edit-start", n(plan.start as f64));
    }
    /// LB/RB in the editor (`Avatar.cycle-face`): the figure at that place takes the next or the previous expression.
    pub(super) fn avatar_cycle_face(&self, place: &str, by: i32) {
        let at = self.faces.borrow().get(place).copied().unwrap_or(0);
        let (next, what) = lco_core::avatar_page::face_cycle(at, by);
        self.faces.borrow_mut().insert(place.to_string(), next);
        if let Some(v) = self.avatar.get() {
            v.called(ME, "react", &[s(place), s(what)]);
        }
    }
    pub fn has_avatar(&self) -> bool {
        text(&self.get("Avatar", "source")) != "none"
    }
    pub fn avatar_lives(&self) -> bool {
        self.get("Avatar", "live") == b(true)
    }
    /// the first time: the ten avatars run in
    pub fn first_time(self: &Rc<Live>) {
        if self.set.borrow().get("seen").is_some()
            || self.has_avatar()
            || self.top().route != "home"
            || !self.top().page.is_empty()
            || !self.layers.borrow().is_empty()
        {
            return;
        }
        self.keep("seen", toml::Value::Boolean(true));
        self.sound("accept");
        self.go("home", "", "first");
    }
    pub fn loud(&self) {
        self.quiet.set(false);
    }
}

#[cfg(test)]
#[path = "avatars_tests.rs"]
mod tests;
