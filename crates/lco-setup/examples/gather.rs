//! Prints what the wizard finds on this PC and what its pages would say. Reads only: the last page, which notes that
//! setup is done, is never opened.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use lco_setup::facts::Facts;
use lco_setup::host::{Host, Pc};
use lco_setup::model::*;
use lco_setup::wizard::Wizard;
use std::sync::Arc;

fn show(items: &[Item]) {
    for item in items {
        match item {
            Item::Row(r) => println!(
                "  {} [{}] {}",
                r.id,
                r.word,
                r.command.as_deref().unwrap_or("")
            ),
            Item::Switch(s) => println!("  switch {} {}", s.id, s.on),
            Item::Pick(p) => println!("  pick {} {}", p.id, p.picked),
            Item::Card(head, names) => println!("  {head}: {}", names.join(", ")),
        }
    }
}

fn main() {
    let pc: Arc<dyn Host> = Arc::new(Pc::new(std::env::vars_os().collect()));
    let start = std::time::Instant::now();
    let facts = Facts::gather(pc.as_ref());
    println!("gathered in {:?}", start.elapsed());
    let mut shown = facts.clone();
    // the settings themselves are the user's own
    shown.config_text = shown.config_text.map(|_| "(there)".into());
    println!("{shown:#?}");
    let mut wizard = Wizard::new(pc);
    wizard.facts(facts);
    wizard.act(Action::Commands(true));
    for page in PAGES.into_iter().filter(|p| *p != PageId::Finish) {
        wizard.act(Action::Go(page));
        println!("== {}", page.name());
        for block in wizard.view().blocks {
            show(&block.items);
        }
    }
}
