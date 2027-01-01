//! A walk through the wizard on a made-up PC, and what each kind of command leaves behind on it.
//!
//! SPDX-License-Identifier: GPL-3.0-only
#![allow(dead_code)]

use lco_setup::demo::Fake;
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
    /// The green button of a page: what it types.
    pub fn all(&mut self, page: PageId) -> Option<String> {
        self.page(page);
        fed(&self.w.act(Action::RunAll))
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
}

pub fn rows(view: &PageView) -> Vec<RowView> {
    fn walk(items: &[Item], out: &mut Vec<RowView>) {
        for item in items {
            match item {
                Item::Row(r) => out.push(r.clone()),
                Item::Fold(f) => walk(&f.items, out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    for b in &view.blocks {
        walk(&b.items, &mut out);
    }
    out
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

/// What each kind of command leaves behind.
pub fn apply(pc: &Fake, line: &str) {
    let words: Vec<&str> = line.split_whitespace().collect();
    if line == "sudo pacman -Syu" {
        pc.answer("checkupdates", 2, "");
    } else if line.starts_with("sudo sed ") {
        pc.file("/etc/pacman.conf", "[core]\n[extra]\n[multilib]\n");
        pc.answer("checkupdates", 2, "");
    } else if line.starts_with("sudo pacman -U ") {
        for path in &words[3..] {
            let file = path.rsplit('/').next().unwrap();
            let stem = file.strip_suffix(".pkg.tar.zst").unwrap();
            let (stem, _arch) = stem.rsplit_once('-').unwrap();
            let (stem, release) = stem.rsplit_once('-').unwrap();
            let (name, version) = stem.rsplit_once('-').unwrap();
            pc.package(&[&format!("{name} {version}-{release}")]);
            if name == "foyer-recorder" {
                pc.file("/usr/lib/lutris-console/gsr/gsr-kms-server", "");
            }
        }
    } else if line.contains(" -S --needed ") {
        let at = words.iter().position(|w| *w == "--needed").unwrap() + 1;
        for name in words[at..].iter().filter(|w| !w.starts_with('-')) {
            pc.package(&[name]);
            let program = match *name {
                "steam" => "steam",
                "ffmpeg" => "ffmpeg",
                "mpv" => "mpv",
                "fuse3" => "fusermount3",
                "rclone" => "rclone",
                "brave-origin-bin" => "brave-origin",
                "umu-launcher" => "umu-run",
                "spotify-launcher" => "spotify-launcher",
                "wine" => "wine",
                "lutris" => {
                    // the one of the system, in its own version
                    pc.behind("lutris", "1.0-1", "0.5.22-1");
                    "lutris"
                }
                _ => continue,
            };
            pc.program(&[program]);
        }
        if words.contains(&"lib32-nvidia-utils") {
            pc.file("/usr/lib32/libGLX_nvidia.so.0", "");
        }
    } else if let Some(at) = words.iter().position(|w| *w == "--components") {
        assert_eq!(words[at + 1], "install", "{line}");
        let ids = words[at + 2..].iter().take_while(|w| **w != "&&");
        for id in ids.filter(|w| !w.starts_with("--")) {
            pc.fetched(id);
        }
        if words.contains(&"steaminput-shim.timer") {
            shim_on(pc);
        }
    } else if line.ends_with(" --list-games") {
        pc.file(".local/share/lutris/pga.db", "library");
    } else if line == "sudo systemctl enable --now inputplumber" {
        pc.answer("systemctl is-active --quiet inputplumber", 0, "");
        pc.answer("systemctl is-enabled --quiet inputplumber", 0, "");
    } else if line.ends_with("enable --now steaminput-shim.timer") {
        shim_on(pc);
    }
    // what remains are tests and Foyer's own steps: they are not needed for what follows
}

pub const TIMER: &str = "systemctl --user is-enabled --quiet steaminput-shim.timer";

fn shim_on(pc: &Fake) {
    pc.answer(TIMER, 0, "");
}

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
