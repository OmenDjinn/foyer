//! Whatever can happen to an installed copy, in any order: updates, stops and faults at any step, ways back, builds put in by
//! hand, files the user wrote. At any moment there is a program to start; after a start that nothing disturbs one whole
//! version is in, and listed; nothing the user wrote is lost. In every third world Foyer is an AppImage, which is moved now and
//! then, also over a second one that lies beside it. `LCO_FUZZ=N` tries N worlds instead of a few.

use super::tests::{What, with};
use super::*;
use crate::set::HELPERS;
use crate::state::{Next, Say, Store};
use crate::testing::{Files, Pc, appimage, files, put as place, starts, v};
use std::fmt::Write;

/// The files that some versions have and some do not, with one of three contents.
const POOL: [&str; 10] = [
    "share/lutris-console/shipped-nxe/nxe/a.slint",
    "share/lutris-console/shipped-nxe/nxe/b.slint",
    "share/lutris-console/shipped-nxe/nxe/sub/c.slint",
    "share/lutris-console/shipped-nxe/nxe/sub/deep/d.slint",
    "share/lutris-console/helper/lco_helper/e.py",
    "share/lutris-console/shipped-extensions/x/main.py",
    "share/applications/org.lutrisconsole.More.desktop",
    "lib/lutris-console/aria2c/aria2c",
    "bin/lco-more",
    "bin/lco-other",
];

struct Dice(u64);

impl Dice {
    /// 0 to `most` - 1
    fn n(&mut self, most: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) as usize % most
    }
}

struct World {
    pc: Pc,
    dice: Dice,
    /// every build that was made
    builds: Vec<Files>,
    /// what the user wrote, and where
    users: Vec<(String, String)>,
    count: usize,
    log: String,
}

fn users(text: &str) -> bool {
    text.starts_with("user ")
}

/// A program that does not start on this PC.
const NO_START: &str = "exit 1\n";

impl World {
    fn new(seed: u64) -> World {
        let image = seed.is_multiple_of(3);
        let mut w = World {
            pc: if image { Pc::of_an_image() } else { Pc::new() },
            dice: Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1),
            builds: vec![],
            users: vec![],
            count: 0,
            log: String::new(),
        };
        let first = w.build("0.1.0");
        w.pc.install(&first);
        std::fs::write(w.pc.p.data.join("lutris-console/state.db"), "").unwrap();
        w
    }

    fn build(&mut self, version: &str) -> Files {
        if self.pc.p.image.is_some() {
            self.count += 1;
            let f = appimage(version, self.count);
            self.builds.push(f.clone());
            return f;
        }
        let mut f = files(version, &[]);
        for rel in POOL {
            if self.dice.n(2) == 0 {
                let n = self.dice.n(3);
                let mut text = format!("{rel} {n}");
                if HELPERS.contains(&rel) {
                    text = format!("#!/bin/sh\n# {text}\n{}", ["", "", NO_START][n]);
                }
                f.insert(rel.into(), text);
            }
        }
        // no two builds have the same program
        self.count += 1;
        let program = f.get_mut("bin/lutris-console").unwrap();
        writeln!(program, "# build {}", self.count).unwrap();
        self.builds.push(f.clone());
        f
    }

    fn page(&self, f: impl FnOnce(&mut Store)) {
        let mut s = Store::open(&self.pc.p);
        f(&mut s);
        assert!(s.save_now());
    }

    fn read(&self, rel: &str) -> Option<String> {
        std::fs::read_to_string(self.pc.p.target(rel)?).ok()
    }

    /// One thing happens.
    fn step(&mut self) {
        let half = waits(&self.pc.p);
        let what = self.dice.n(12);
        match what {
            // an update is fetched
            0..=2 => {
                self.count += 1;
                let version = format!("0.{}.0", self.count + 1);
                let f = self.build(&version);
                self.say(&format!("fetch {version}"));
                self.pc.ready(&version, &f);
            }
            // a start that is stopped, or in which something fails
            3..=5 => {
                let how = [What::Kill, What::FailOnce, What::Fail][self.dice.n(3)];
                let at = self.dice.n(34);
                self.say(&format!("start, {how:?} at {at}"));
                let pc = &self.pc;
                with(at, how, || {
                    pc.starts();
                });
            }
            6 => {
                self.say("it runs");
                self.page(|s| {
                    s.state.trial_passed();
                });
            }
            7 => {
                self.say("closed early");
                self.page(|s| s.state.trial_open());
            }
            // the page's way back, or the way forward again; it is not offered while files wait
            8 if !half => {
                self.say("go back");
                let here = v(&self.pc.version());
                self.page(|s| {
                    s.bind();
                    let p = s.state.previous.clone();
                    s.state.next = p.map(|p| match p.version > here {
                        true => Next::update(p),
                        false => Next::back(p),
                    });
                });
            }
            9 => {
                let kill = self.dice.n(2) == 0;
                let at = self.dice.n(34);
                self.say(&format!("--undo-update, stopped: {kill} at {at}"));
                let p = &self.pc.p;
                let undo = || drop(crate::start::undo(p));
                match kill {
                    true => drop(with(at, What::Kill, undo)),
                    false => undo(),
                }
            }
            // `scripts/install.sh`: it refuses when a file that somebody changed is in the way
            10 => {
                let f = self.build("0.1.0");
                let refused = f
                    .keys()
                    .any(|rel| self.read(rel).is_some_and(|t| users(&t)));
                self.say(&format!("install by hand, refused: {refused}"));
                if !refused {
                    self.pc.install(&f);
                }
            }
            // the user writes a file, also where none of Foyer's lies
            11 if !half && self.pc.p.image.is_none() => {
                let rel = POOL[self.dice.n(7)];
                self.count += 1;
                let text = format!("user {}", self.count);
                self.say(&format!("{text} in {rel}"));
                if let Some(was) = self.read(rel) {
                    self.users.retain(|(_, t)| *t != was);
                }
                place(&self.pc.p.target(rel).unwrap(), &text, rel);
                self.users.push((rel.into(), text));
            }
            // an AppImage is given another name
            11 if !half && self.pc.p.image.is_some() && self.dice.n(2) == 0 => {
                self.count += 1;
                let name = format!("F{}.AppImage", self.count);
                self.say(&format!("moved to {name}"));
                let was = self.pc.p.program();
                let file = was.with_file_name(name);
                std::fs::rename(was, &file).unwrap();
                self.pc.p.image.as_mut().unwrap().file = file;
            }
            // it is put in the place of another one, and then gets a name of its own again
            11 if !half && self.pc.p.image.is_some() && self.dice.n(2) == 0 => {
                self.say("moved over another AppImage");
                let second = self.pc.second(&appimage("0.1.0", 500));
                starts(&second);
                let mut s = Store::open(&second);
                s.bind();
                s.save();
                let (was, before) = (self.pc.p.program(), self.pc.state());
                // not after a move without a start, and not when somebody put another file there
                let known = before.installed == Manifest::read(&self.pc.p).id();
                std::fs::rename(&was, second.program()).unwrap();
                self.pc.p.image = second.image;
                self.pc.starts();
                let s = self.pc.state();
                let quiet = known && before.next.is_none() && before.trial.is_none();
                if quiet && s.previous != before.previous {
                    self.fail("it forgot the version before");
                }
                std::fs::rename(self.pc.p.program(), &was).unwrap();
                self.pc.p.image.as_mut().unwrap().file = was;
            }
            // another one is started, and leaves everything of this one as it is
            11 if self.pc.p.image.is_some() => {
                self.say("another AppImage");
                let second = self.pc.second(&appimage("0.1.0", 500));
                let before = Pc::all_in(&self.pc.p.updates());
                starts(&second);
                let mut s = Store::open(&second);
                s.bind();
                s.save();
                s.prune();
                if Pc::all_in(&self.pc.p.updates()) != before {
                    self.fail("the other one changed something");
                }
                std::fs::remove_file(second.program()).unwrap();
            }
            _ => {
                self.say("the console tidies up");
                Store::open(&self.pc.p).prune();
            }
        }
        self.check_always();
    }

    fn say(&mut self, t: &str) {
        writeln!(self.log, "  {t}").unwrap();
    }

    fn fail(&self, why: &str) -> ! {
        panic!("{why}\n{}{:#?}", self.log, self.pc.installed().keys());
    }

    /// There is a program of one of the builds, and what the user wrote is somewhere.
    fn check_always(&self) {
        let program = self.read(PROGRAM).unwrap_or_default();
        if !self.builds.iter().any(|b| b[PROGRAM] == program) {
            self.fail("no program");
        }
        for (rel, text) in &self.users {
            let mut there = vec![self.pc.p.target(rel).unwrap()];
            let changed = self.pc.p.updates().join("changed");
            for e in std::fs::read_dir(changed).into_iter().flatten().flatten() {
                there.push(e.path().join(rel));
            }
            let is = |f: &PathBuf| std::fs::read_to_string(f).is_ok_and(|t| t == *text);
            if !there.iter().any(is) {
                self.fail(&format!("{text} in {rel} is lost"));
            }
        }
    }

    /// A start that nothing disturbs, and then one whole version.
    fn check_whole(&mut self) {
        self.say("a start");
        self.pc.starts();
        self.check_always();
        let s = self.pc.state();
        if waits(&self.pc.p) {
            let j = Journal::read(&self.pc.p).unwrap();
            if j.tries < TRIES || s.say != Some(Say::Stuck) {
                self.fail("the swap is not finished");
            }
            self.say("--undo-update");
            if let Err(e) = crate::start::undo(&self.pc.p) {
                // it finishes the swap first, whatever comes after that
                self.say(&e);
            }
        }
        let have = self.pc.installed();
        let listed = Manifest::read(&self.pc.p);
        let build = (self.builds.iter())
            .find(|b| b[PROGRAM] == have[PROGRAM])
            .unwrap();
        for (rel, text) in build {
            // an update goes without this one, and what was there stays
            if text.ends_with(NO_START) {
                continue;
            }
            if have.get(rel).is_none_or(|t| t != text && !users(t)) {
                self.fail(&format!("{rel} is not the one of this version"));
            }
        }
        for (rel, text) in &have {
            let Some(at) = self.pc.p.target(rel) else {
                self.fail(&format!("{rel} is left over"));
            };
            if users(text) {
                continue;
            }
            if self.pc.p.image.is_none() && listed.sum(&at) != Some(&sums::of(text.as_bytes())) {
                self.fail(&format!("{rel} is not listed"));
            }
            // an extension that this version does not bring stays
            if !build.contains_key(rel) && rel.starts_with("share/") && extension(rel).is_none() {
                self.fail(&format!("{rel} is of another version"));
            }
        }
        if let Some(f) = listed.paths().find(|f| !f.exists()) {
            self.fail(&format!("{} is listed and not there", f.display()));
        }
        let s = self.pc.state();
        for n in s.previous.iter().chain(s.next.iter().map(|n| &n.set)) {
            let set = Set::open(&self.pc.p.sets(), &n.id).and_then(|s| s.check());
            if let Err(e) = set {
                self.fail(&format!("{} is kept, but: {e}", n.version));
            }
        }
    }
}

#[test]
fn whatever_happens_one_whole_version_is_in() {
    let worlds: u64 = (std::env::var("LCO_FUZZ").ok())
        .and_then(|t| t.parse().ok())
        .unwrap_or(60);
    let threads = 6;
    std::thread::scope(|s| {
        for t in 0..threads {
            s.spawn(move || {
                for seed in (0..worlds).filter(|n| n % threads == t) {
                    let mut w = World::new(seed + 1);
                    for _ in 0..12 {
                        w.step();
                        if w.dice.n(3) == 0 {
                            w.check_whole();
                        }
                    }
                    w.check_whole();
                }
            });
        }
    });
}
