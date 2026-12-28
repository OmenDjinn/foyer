//! The settings page "Theme" (Settings, Customization; Theme API 1.49): which theme the console has on, and another one in its place.
//! It is the console's own and the same in every theme, so the way out of a theme does not hang on a screen the theme draws. A console
//! that has NXE alone has no such page. SPDX-License-Identifier: GPL-3.0-only
use super::*;

/// The page, and its one row.
pub(super) const PAGE: &str = "theme";

impl Live {
    /// There are two to choose from: NXE is always there.
    pub(super) fn theme_page_there(&self) -> bool {
        self.theme_id.is_some() || !self.themes.is_empty()
    }
    /// Every theme one can choose, NXE first: id and name.
    fn theme_choices(&self) -> Vec<(String, String)> {
        let others = self.themes.iter().map(|t| (t.id.clone(), t.name.clone()));
        std::iter::once(("nxe".into(), "NXE".into()))
            .chain(others)
            .collect()
    }
    /// Where the one that is shown stands among them.
    fn theme_at(&self, l: &[(String, String)]) -> Option<usize> {
        let id = self.theme_id.as_deref().unwrap_or("nxe");
        l.iter().position(|t| t.0 == id)
    }
    /// The name of the one that is shown.
    pub(super) fn theme_summary(&self) -> String {
        let l = self.theme_choices();
        self.theme_at(&l)
            .map(|i| l[i].1.clone())
            .unwrap_or_default()
    }
    pub(super) fn theme_rows(&self) -> Vec<Value> {
        let l = self.theme_choices();
        vec![self.row(
            PAGE,
            "choice",
            "Theme",
            &[
                ("choices", self.choices(&l)),
                ("selected", n(self.theme_at(&l).map_or(-1.0, |i| i as f64))),
                (
                    "help",
                    s("The look of the whole console. It starts again with the one you choose."),
                ),
            ],
        )]
    }
    /// The one at this place is chosen: the console starts again with it, or says why it does not.
    pub(super) fn theme_choose(self: &Rc<Live>, i: usize) {
        if let Some((id, _)) = self.theme_choices().get(i) {
            self.take_theme(id);
        }
    }
}

#[cfg(test)]
#[path = "theme_page_tests.rs"]
mod tests;
