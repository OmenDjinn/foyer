//! What the shared check says of Foyer's own parts (`lco_parts`). Foyer's Updates and Extensions go by the same, so the two never
//! disagree about what is there and whether it is the right one.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use lco_parts::check::Word;
use lco_parts::outside::Origin;
use lco_parts::page::View;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, Default)]
pub struct Parts(pub BTreeMap<&'static str, View>);

impl Parts {
    pub fn view(&self, id: &str) -> Option<&View> {
        self.0.get(id)
    }

    /// Foyer can work with the one that is here, whoever brought it.
    pub fn usable(&self, id: &str) -> bool {
        self.view(id).is_some_and(|v| v.report.usable())
    }

    /// One of ours is here and works, or one the user made: not the normal one of the system.
    pub fn ours(&self, id: &str) -> bool {
        self.usable(id) && self.view(id).is_some_and(|v| v.report.word != Word::Spare)
    }

    /// The program that Foyer uses.
    pub fn program(&self, id: &str) -> Option<&Path> {
        let r = &self.view(id)?.report;
        r.path.as_deref().filter(|_| r.usable())
    }

    /// The version that was fetched on its own, when that is the one in use.
    pub fn fetched(&self, id: &str) -> Option<&str> {
        let r = &self.view(id)?.report;
        r.version.as_deref().filter(|_| r.origin.is_none())
    }

    /// It is one of the user's own.
    pub fn own(&self, id: &str) -> bool {
        self.view(id)
            .is_some_and(|v| v.report.origin == Some(Origin::Own))
    }
}
