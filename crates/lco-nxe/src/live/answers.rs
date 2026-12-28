//! The callbacks of the theme: what the theme's buttons, lists and forms call, and what the host answers.
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;

impl Live {
    pub(super) fn answers(self: &Rc<Live>, c: &ComponentInstance) {
        #[allow(clippy::type_complexity)]
        let on = |g: &str, q: &str, f: Box<dyn Fn(&Rc<Live>, &[Value]) -> Value>| {
            let h = Rc::downgrade(self);
            if let Err(e) = c.set_global_callback(g, q, move |a| match h.upgrade() {
                Some(h) => f(&h, a),
                None => Value::Void,
            }) {
                tracing::warn!("{g}.{q}: {e}");
            }
        };
        // ---- the decks of the categories
        self.decks_start();
        on(
            "Decks",
            "find",
            Box::new(|h, a| h.deck_find(&text(&arg(a, 0)))),
        );
        // ---- pictures and words
        on(
            "Lco",
            "asset",
            Box::new(|h, a| {
                let k = text(&arg(a, 0));
                Value::Image(
                    h.picture(&format!("asset {k}"), || {
                        h.slot_file(&k).and_then(|p| load(&p))
                    })
                    .unwrap_or_else(clear),
                )
            }),
        );
        on(
            "Lco",
            "asset-source",
            Box::new(|h, a| s(&h.slot_state(&text(&arg(a, 0))))),
        );
        on(
            "Lco",
            "icon",
            Box::new(|h, a| {
                let k = text(&arg(a, 0));
                Value::Image(
                    h.picture(&format!("icon {k}"), || {
                        h.icon_file(&k)
                            .and_then(|p| load(&p))
                            .or_else(|| h.emblem(&k))
                    })
                    .unwrap_or_else(clear),
                )
            }),
        );
        on(
            "Lco",
            "font",
            Box::new(|h, a| s(&h.family(&format!("slot:{}", text(&arg(a, 0)))))),
        );
        on(
            "Lco",
            "has",
            Box::new(|h, a| {
                b(
                    features(h.modes_kept(), h.saves_there(), h.shared.overlay_on())
                        .contains(&text(&arg(a, 0)).as_str()),
                )
            }),
        );
        on("Lco", "tr", Box::new(|_, a| arg(a, 0)));
        on(
            "Lco",
            "token-color",
            Box::new(|_, _| Value::Brush(color("#9aa0a8").into())),
        );
        on(
            "Params",
            "color-of",
            Box::new(|h, a| {
                Value::Brush(
                    h.value(&text(&arg(a, 0)))
                        .map(|v| color(&v))
                        .unwrap_or(Color::from_argb_u8(0, 0, 0, 0))
                        .into(),
                )
            }),
        );
        on(
            "Params",
            "num-of",
            Box::new(|h, a| {
                n(h.value(&text(&arg(a, 0)))
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0.0))
            }),
        );
        on(
            "Params",
            "flag-of",
            Box::new(|h, a| b(h.value(&text(&arg(a, 0))).as_deref() == Some("true"))),
        );
        on(
            "Params",
            "text-of",
            Box::new(|h, a| s(&h.value(&text(&arg(a, 0))).unwrap_or_default())),
        );
        on(
            "Params",
            "options-of",
            Box::new(|h, a| {
                let key = text(&arg(a, 0));
                let on = h.value(&key).unwrap_or_default();
                rows(
                    h.option_ids(&key)
                        .into_iter()
                        .map(|(id, label)| {
                            h.made(
                                "choice",
                                &[
                                    ("id", s(&id)),
                                    ("label", s(&label)),
                                    ("enabled", b(true)),
                                    ("checked", b(id == on)),
                                    ("detail", s(" ")),
                                ],
                            )
                        })
                        .collect(),
                )
            }),
        );
        on(
            "ThemeStore",
            "get",
            Box::new(|h, a| s(&h.kept("store", &text(&arg(a, 0))).unwrap_or_default())),
        );
        on(
            "Nav",
            "recall",
            Box::new(|h, a| n(*h.memory.borrow().get(&text(&arg(a, 0))).unwrap_or(&0) as f64)),
        );
        // 1.21: the logo editor's moves, answered at once (the theme calls them every frame while a stick is held)
        on(
            "LogoEditor",
            "frame",
            Box::new(|h, a| {
                h.logo_frame_is(&arg(a, 0));
                Value::Void
            }),
        );
        on(
            "LogoEditor",
            "grow",
            Box::new(|h, a| Value::Bool(h.logo_grow(num(&arg(a, 0))))),
        );
        on(
            "LogoPlaces",
            "place-of",
            Box::new(|h, a| h.logo_place_of(&text(&arg(a, 0)))),
        );
        on(
            "Library",
            "find-index",
            Box::new(|h, a| {
                n(h.index_of(&text(&arg(a, 0)))
                    .map(|i| i as f64)
                    .unwrap_or(-1.0))
            }),
        );
        // ---- avatars
        on(
            "Avatar",
            "frame-of",
            Box::new(|h, a| {
                h.avatar
                    .get()
                    .map(|v| v.frame_of(ME, a))
                    .unwrap_or_else(|| Value::Image(clear()))
            }),
        );
    }
}
