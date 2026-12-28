//! The settings page "Accessibility" (Theme API 1.49) of a theme of its own: the text size, when its theme.toml names some
//! (`font_scales`), the movement, and its own settings of the section "Accessibility". The text size is kept for each theme, and the
//! guide over a game has the same one. NXE has no such page: it has one text size. SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_core::ui_words::font_scale_text;
use lco_themes::params::{FONT_SCALE_MAX, FONT_SCALE_MIN};

/// The page.
pub(super) const PAGE: &str = "access";
/// The section of a `[[param]]` that stands on it.
pub(super) const SECTION: &str = "Accessibility";
/// The row of the text size.
const TEXT_SIZE: &str = "text-size";
/// Where the text size of the theme is kept, beside its own settings.
const KEPT: &str = "font_scale";

/// The one of `sizes` that is nearest to `to`.
fn nearest(sizes: &[f64], to: f64) -> Option<usize> {
    (0..sizes.len()).min_by(|a, b| (sizes[*a] - to).abs().total_cmp(&(sizes[*b] - to).abs()))
}

pub(super) fn number(v: &toml::Value) -> Option<f64> {
    v.as_float().or(v.as_integer().map(|i| i as f64))
}

impl Live {
    /// The theme has something for the page.
    pub(super) fn access_there(&self) -> bool {
        let own = |p: &toml::Table| str_of(p, "section") == SECTION;
        self.theme_id.is_some()
            && (!self.text_sizes().is_empty() || self.list("param").iter().any(own))
    }

    /// The text sizes the theme offers, the smallest first; 1.0 is as it was designed. A single one is no choice.
    pub(super) fn text_sizes(&self) -> Vec<f64> {
        let named = self.toml.get("font_scales").and_then(|v| v.as_array());
        let Some(l) = named.filter(|_| self.theme_id.is_some()) else {
            return vec![];
        };
        let mut l: Vec<f64> = l
            .iter()
            .filter_map(number)
            .filter(|v| (FONT_SCALE_MIN..=FONT_SCALE_MAX).contains(v))
            .collect();
        l.sort_by(f64::total_cmp);
        l.dedup();
        if l.len() < 2 { vec![] } else { l }
    }

    fn text_size_at(&self) -> Vec<String> {
        vec!["themes".into(), self.theme_id.clone().unwrap_or_default()]
    }

    /// The text size of the theme that is shown.
    pub(super) fn text_size(&self) -> f64 {
        let sizes = self.text_sizes();
        let kept = self.kept_in(&self.text_size_at(), KEPT);
        let to = kept.as_ref().and_then(number).unwrap_or(1.0);
        nearest(&sizes, to).map_or(1.0, |i| sizes[i])
    }

    /// `Themes.set-font-scale`, and a choice on the page: the nearest size the theme has.
    pub(super) fn text_size_set(self: &Rc<Live>, to: f64) {
        let sizes = self.text_sizes();
        let Some(i) = nearest(&sizes, to) else {
            self.refuse("The text size does not work in NXE yet.");
            return;
        };
        self.accept();
        self.keep_in(
            &self.text_size_at(),
            KEPT,
            Some(toml::Value::Float(sizes[i])),
        );
        self.text_size_put();
        self.page_settings();
    }

    /// `Themes.step-font-scale`: the next size the theme has.
    pub(super) fn text_size_step(self: &Rc<Live>, dir: i32, wrap: bool) {
        let sizes = self.text_sizes();
        let last = sizes.len() as i64 - 1;
        let at = nearest(&sizes, self.text_size()).map_or(0, |i| i as i64);
        let to = match at + i64::from(dir.signum()) {
            i if i > last && wrap => 0,
            i if i < 0 && wrap => last,
            i => i.clamp(0, last.max(0)),
        };
        self.text_size_set(sizes.get(to as usize).copied().unwrap_or(1.0));
    }

    pub(super) fn text_size_put(&self) {
        let size = self.text_size();
        self.put("Params", "font-scale", n(size));
        self.put("Themes", "font-scale", n(size));
        self.put("Themes", "font-scale-text", s(&font_scale_text(size)));
    }

    /// The rows of the page; the theme's own settings stand under them.
    pub(super) fn access_rows(&self) -> Vec<Value> {
        let sizes = self.text_sizes();
        let mut l = vec![];
        if let Some(at) = nearest(&sizes, self.text_size()) {
            let words = |v: &f64| (v.to_string(), font_scale_text(*v));
            let choices: Vec<_> = sizes.iter().map(words).collect();
            l.push(self.row(
                TEXT_SIZE,
                "choice",
                "Text size",
                &[
                    ("text", s(&choices[at].1)),
                    ("choices", self.choices(&choices)),
                    ("selected", n(at as f64)),
                    ("help", s("In the console and over a game.")),
                ],
            ));
        }
        l.push(self.motion_row());
        l
    }

    /// A choice on the page that is not one of the theme's own settings.
    pub(super) fn access_choose(self: &Rc<Live>, id: &str, i: usize) -> bool {
        match id {
            TEXT_SIZE => {
                if let Some(to) = self.text_sizes().get(i) {
                    self.text_size_set(*to);
                }
            }
            "motion" => self.motion_choose(i),
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
#[path = "access_tests.rs"]
mod tests;
