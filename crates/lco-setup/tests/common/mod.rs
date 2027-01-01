//! A walk through the wizard on a made-up PC, and what each kind of command leaves behind on it.
//!
//! SPDX-License-Identifier: GPL-3.0-only
#![allow(dead_code)]

use lco_setup::demo::{Fake, HELPERS};
use lco_setup::facts::Facts;
use lco_setup::model::*;
use lco_setup::wizard::Wizard;
use std::sync::Arc;

pub struct Walk {
    pub pc: Arc<Fake>,
    pub w: Wizard,
}

impl Walk {
    pub fn new(pc: Fake) -> Walk {
        let pc = Arc::new(pc);
        let w = Wizard::new(pc.clone());
        let mut walk = Walk { pc, w };
        walk.look();
        walk
    }
    /// The same with the commands shown: every row is there, with its line.
    pub fn open(pc: Fake) -> Walk {
        let mut walk = Walk::new(pc);
        walk.w.act(Action::Commands(true));
        walk
    }
    pub fn look(&mut self) -> Vec<Effect> {
        let facts = Facts::gather(self.pc.as_ref());
        self.w.facts(facts)
    }
    pub fn page(&mut self, id: PageId) -> PageView {
        self.w.act(Action::Go(id));
        self.w.view()
    }
    pub fn find(&mut self, page: PageId, id: &str) -> Option<RowView> {
        rows(&self.page(page)).into_iter().find(|r| r.id == id)
    }
    pub fn row(&mut self, page: PageId, id: &str) -> RowView {
        self.find(page, id)
            .unwrap_or_else(|| panic!("no row {id} on {page:?}"))
    }
    pub fn line(&mut self, page: PageId, id: &str) -> String {
        self.row(page, id).command.unwrap_or_default()
    }
    /// The button of a page: what it types first.
    pub fn all(&mut self, page: PageId) -> Option<String> {
        self.page(page);
        fed(&self.w.act(Action::RunAll))
    }
    /// One press on the button of a page, and everything it leads to. `fails`: a line with this in it ends with an error.
    pub fn press(&mut self, page: PageId, fails: &str) -> Vec<String> {
        let mut lines = Vec::new();
        let mut next = self.all(page);
        while let Some(line) = next {
            let code = i32::from(!fails.is_empty() && line.contains(fails));
            next = fed(&self.carry_out(&line, code));
            lines.push(line);
            assert!(lines.len() < 20, "{lines:?}");
        }
        lines
    }
    pub fn run(&mut self, page: PageId, id: &str) -> Option<String> {
        self.page(page);
        fed(&self.w.act(Action::Run(id.into())))
    }
    /// Does what the line would do to the PC, then lets the wizard see it.
    pub fn carry_out(&mut self, line: &str, code: i32) -> Vec<Effect> {
        if code == 0 {
            apply(&self.pc, line);
        }
        assert!(self.w.ended(code).contains(&Effect::Look));
        self.look()
    }
    /// The line ends with `code`, after the terminal printed `said`.
    pub fn end(&mut self, line: &str, code: i32, said: &str) -> Vec<Effect> {
        self.w.ended(code);
        self.w
            .printed(&format!("Checked your PC\n$ {line}\n{said}\n$"));
        self.look()
    }
    pub fn config(&self) -> String {
        self.pc.text(CONFIG).unwrap_or_default()
    }
}

pub const CONFIG: &str = ".config/lutris-console/config.toml";
pub const APP_LOCK: &str = ".local/share/lutris-console/app.lock";
/// Foyer's own program for the parts, out of the image.
pub const RUN: &str = "/tmp/.mount_Foyer/AppRun --components install";

/// Nothing waits for an update.
pub fn ready(pc: Fake) -> Fake {
    pc.up_to_date();
    pc
}

/// Every row a page shows, and what its switches and cards say.
pub fn rows(view: &PageView) -> Vec<RowView> {
    let items = view.blocks.iter().flat_map(|b| &b.items);
    let row = |i: &Item| match i {
        Item::Row(r) => Some(r.clone()),
        _ => None,
    };
    items.filter_map(row).collect()
}

pub fn ids(view: &PageView) -> Vec<String> {
    rows(view).into_iter().map(|r| r.id).collect()
}

/// The names in the box at the top.
pub fn card(view: &PageView) -> (String, Vec<String>) {
    let items = view.blocks.iter().flat_map(|b| &b.items);
    let card = |i: &Item| match i {
        Item::Card(head, names) => Some((head.clone(), names.clone())),
        _ => None,
    };
    items.filter_map(card).next().unwrap_or_default()
}

pub fn switches(view: &PageView) -> Vec<SwitchView> {
    let items = view.blocks.iter().flat_map(|b| &b.items);
    let switch = |i: &Item| match i {
        Item::Switch(s) => Some(s.clone()),
        _ => None,
    };
    items.filter_map(switch).collect()
}

pub fn fed(effects: &[Effect]) -> Option<String> {
    effects.iter().find_map(|e| match e {
        Effect::Feed(line) => Some(line.clone()),
        _ => None,
    })
}

pub fn toasts(effects: &[Effect]) -> String {
    let toast = |e: &Effect| match e {
        Effect::Toast(t) => Some(t.clone()),
        _ => None,
    };
    effects
        .iter()
        .filter_map(toast)
        .collect::<Vec<_>>()
        .join("\n")
}

/// What each kind of command leaves behind.
pub fn apply(pc: &Fake, line: &str) {
    let words: Vec<&str> = line.split_whitespace().collect();
    if line.contains("pacman -Syu") || line == "garuda-update" {
        pc.up_to_date();
        if line.starts_with("sudo sed ") {
            pc.file("/etc/pacman.conf", "[core]\n[extra]\n[multilib]\n");
        }
    } else if line.contains("dl.brave.com") {
        pc.program(&["brave-origin"]);
    } else if line.contains(" -S --needed ") || line.contains(" install -y ") {
        let after = match line.contains(" -S ") {
            true => "--needed",
            false => "-y",
        };
        let at = words.iter().position(|w| *w == after).unwrap() + 1;
        for name in words[at..].iter().filter(|w| !w.starts_with('-')) {
            pc.package(&[name]);
            let program = match *name {
                "fuse3" => "fusermount3",
                "brave-origin-bin" => "brave-origin",
                name => name,
            };
            pc.program(&[program]);
        }
    } else if let Some(at) = words.iter().position(|w| *w == "--components") {
        assert_eq!(words[at + 1], "install", "{line}");
        let ids = words[at + 2..].iter().take_while(|w| **w != "&&");
        for id in ids.filter(|w| !w.starts_with("--")) {
            pc.fetched(id);
            match *id {
                "recorder" => pc.file(HELPERS[1], ""),
                "lutris" => pc.fetched("lutris-base"),
                _ => {}
            }
        }
        if words.contains(&"steaminput-shim.timer") {
            pc.answer(TIMER, 0, "");
        }
    } else if line.ends_with(" --install") {
        let file = pc.text("Downloads/Foyer.AppImage").unwrap();
        pc.file("Applications/Foyer.AppImage", &file);
    }
}

pub const TIMER: &str = "systemctl --user is-enabled --quiet steaminput-shim.timer";

/// What only the user can do.
pub fn by_hand(pc: &Fake) {
    pc.file(
        ".local/share/Steam/steamapps/appmanifest_1.acf",
        "\"StateFlags\"  \"4\"\n",
    );
    pc.file(
        ".local/share/Steam/config/loginusers.vdf",
        "\"AccountName\"  \"player\"\n",
    );
    pc.file(".config/millennium/config.json", "{}");
}
