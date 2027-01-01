//! What makes a download go on by itself: one that got into trouble (the line, the server, the engine, an address that
//! ran out) or was left by the console's last run is kept here until the engine has it again and bytes come. It keeps
//! its row and its id the whole time. SPDX-License-Identifier: GPL-3.0-only

use super::left::{self, Progress, Store, bytes_of, is_begun, is_there, notes_of, part_of};
use super::*;
use dl::Ending;

/// How patient the console is.
#[derive(Clone, Debug)]
pub struct Patience {
    /// how long to wait before each new try; the last one goes on for good
    pub steps: Vec<Duration>,
    /// with a network, but without one new byte: for a download that never got any ...
    pub first: Duration,
    /// ... and for one that was under way
    pub after: Duration,
    /// one that is under way and gets nothing for so long is said to wait
    pub quiet: Duration,
    /// how long the host has to come up with a new address
    pub link: Duration,
    /// is there a way out of this computer?
    pub online: fn() -> bool,
}

impl Default for Patience {
    fn default() -> Patience {
        let s = Duration::from_secs;
        Patience {
            steps: [3, 5, 10, 20, 30].map(s).to_vec(),
            first: s(5 * 60),
            after: s(3 * 3600),
            quiet: s(10),
            link: s(45),
            online,
        }
    }
}

/// A download that does not get anywhere at the moment.
#[derive(Clone, Debug, Default)]
pub(super) struct Trouble {
    /// the engine does not have it
    loose: bool,
    /// when the engine gets it; None = not by itself (it is paused)
    at: Option<Instant>,
    tries: usize,
    /// how long it went without a new byte while there was a network
    waited: Duration,
    /// the most bytes it ever had
    best: u64,
    /// new addresses without a new byte since
    links: u32,
    /// it was begun from nothing once already
    begun_again: bool,
    /// what it says when the patience is over
    words: String,
}

const SERVER: &str = "waiting for the server";
const INTERNET: &str = "waiting for the internet";
const LINK: &str = "getting a new link";
const ENGINE: &str = "starting again";
pub(super) const NO_ENGINE: &str = "the download engine is not running";
const NOT_REACHED: &str = "the server could not be reached";

/// A new id for a download, in the engine's own form.
pub(super) fn new_id() -> String {
    use std::hash::{BuildHasher, Hasher, RandomState};
    let mut h = RandomState::new().build_hasher();
    h.write_u64(now_s());
    format!("{:016x}", h.finish().max(1))
}

fn is_id(s: &str) -> bool {
    s.len() == 16 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Is there a default route, over either internet protocol? True when it cannot be told.
pub fn online() -> bool {
    let read = |p| std::fs::read_to_string(p).ok();
    let (four, six) = (read("/proc/net/route"), read("/proc/net/ipv6_route"));
    if four.is_none() && six.is_none() {
        return true;
    }
    has_way_out(&four.unwrap_or_default(), &six.unwrap_or_default())
}

pub(super) fn has_way_out(four: &str, six: &str) -> bool {
    let up = |flags: &str| u32::from_str_radix(flags, 16).is_ok_and(|f| f & 1 == 1);
    let four = four.lines().any(|l| {
        let w: Vec<&str> = l.split_whitespace().collect();
        w.len() > 7 && w[1] == "00000000" && w[7] == "00000000" && up(w[3])
    });
    four || six.lines().any(|l| {
        let w: Vec<&str> = l.split_whitespace().collect();
        w.len() > 9 && w[0].bytes().all(|b| b == b'0') && w[1] == "00" && w[9] != "lo" && up(w[8])
    })
}

/// The name itself, then the ones aria2 numbers ("mod.1.zip").
fn names(p: &Path) -> impl Iterator<Item = PathBuf> + '_ {
    let part = |x: Option<&std::ffi::OsStr>| x.unwrap_or_default().to_string_lossy().into_owned();
    let (stem, ext) = (part(p.file_stem()), part(p.extension()));
    let dot = if ext.is_empty() { "" } else { "." };
    let more = (1..10_000).map(move |n| p.with_file_name(format!("{stem}.{n}{dot}{ext}")));
    std::iter::once(p.to_path_buf()).chain(more)
}

/// The first name nobody uses.
fn free_name(p: &Path) -> PathBuf {
    names(p)
        .find(|p| !is_there(p) && !is_begun(p))
        .unwrap_or_else(|| p.to_path_buf())
}

/// The name aria2 itself would take: it passes by whole files only. 1.37 goes on with an unfinished one, whoever's it is,
/// aria2-next with one of another row.
fn engines_name(p: &Path) -> PathBuf {
    names(p)
        .find(|p| !is_there(p) || is_begun(p))
        .unwrap_or_else(|| p.to_path_buf())
}

/// What there is of an unfinished file of ours.
enum Left {
    /// aria2 1.37's: notes beside the file
    Notes,
    /// aria2-next's: in this database
    Stored(Store, Progress),
    /// aria2-next's, and no database knows it any more: Varia's forgets ours when it starts again
    Lost,
}

impl Worker {
    pub(super) fn is_loose(&self, id: &str) -> bool {
        self.trouble.get(id).is_some_and(|t| t.loose)
    }

    /// Something is waited for: the manager looks every second.
    pub(super) fn waits(&self) -> bool {
        self.trouble.values().any(|t| !t.loose || t.at.is_some())
    }

    /// Paused, and with no engine: none has to run for it.
    pub(super) fn rests(&self, id: &str) -> bool {
        (self.trouble.get(id)).is_some_and(|t| t.loose && t.at.is_none())
    }

    fn unfinished(&self) -> Vec<usize> {
        (0..self.records.len())
            .filter(|&i| !self.records[i].state.finished())
            .collect()
    }

    fn hold_words(&self) -> &'static str {
        if self.online { SERVER } else { INTERNET }
    }

    /// Over, and why.
    pub(super) fn fail(&mut self, i: usize, words: &str) {
        let r = &mut self.records[i];
        r.state = State::Failed;
        r.error = words.into();
        r.finished_at = now_s();
        (r.speed, r.wants_link) = (0, false);
        r.hold.clear();
        self.trouble.remove(&r.id);
        self.save();
    }

    /// The engine does not have it any more (or never had). It gets it `after` so long; one that is paused, or that
    /// this console has no business with (a trial run), stays where it is.
    pub(super) fn loosen(&mut self, i: usize, after: Duration, hold: &str) {
        let r = &mut self.records[i];
        if self.to_pause.remove(&r.id) {
            r.state = State::Paused;
        }
        let runs = r.state != State::Paused;
        let t = self.trouble.entry(r.id.clone()).or_default();
        t.loose = true;
        t.best = t.best.max(r.done);
        t.at = (runs && self.goes_on).then(|| Instant::now() + after);
        if runs {
            r.state = State::Waiting;
        }
        r.hold = if t.at.is_some() { hold } else { "" }.into();
        (r.speed, r.finished_at, r.wants_link) = (0, 0, false);
        r.error.clear();
    }

    /// Every unfinished one is without an engine: at the console's start, and when the engine went away.
    pub(super) fn loosen_all(&mut self, after: Duration, hold: &str) {
        for i in self.unfinished() {
            if !self.is_loose(&self.records[i].id) {
                self.loosen(i, after, hold);
            }
        }
        self.save();
    }
    pub(super) fn engine_lost_them(&mut self) {
        for i in self.unfinished() {
            if !self.is_loose(&self.records[i].id) {
                self.drop_unmeasured(i);
            }
        }
        let after = self.patience.steps[0].min(Duration::from_secs(1));
        self.loosen_all(after, ENGINE);
    }

    /// It ended for a reason that may pass: the same again in a while.
    fn again(&mut self, i: usize, words: &str) {
        let id = self.records[i].id.clone();
        let tries = self.trouble.get(&id).map_or(0, |t| t.tries);
        let wait = self.patience.steps[tries.min(self.patience.steps.len() - 1)];
        // the engine tried it: it was not paused, and this console has to do with it, a trial run too
        self.records[i].state = State::Waiting;
        self.loosen(i, wait, "");
        if self.records[i].state == State::Paused {
            return self.save();
        }
        let hold = self.hold_words();
        if let Some(t) = self.trouble.get_mut(&id) {
            t.tries += 1;
            t.at = Some(Instant::now() + wait);
            t.words = words.into();
            self.records[i].hold = hold.into();
        }
        self.save();
    }

    /// What the engine says about one of the records. True when it is worth writing down at once (not a few bytes more).
    pub(super) fn told(&mut self, i: usize, st: &Value) -> bool {
        let old = self.records[i].clone();
        let id = old.id.clone();
        let mut new = old.clone();
        apply_status(&mut new, st);
        if new.state == State::Paused || new.state == State::Done {
            self.to_pause.remove(&id);
        }
        if text(st, "status") == "error" {
            let (code, message) = (text(st, "errorCode"), text(st, "errorMessage"));
            self.ended(i, new, dl::ending(&code, &message));
            return true;
        }
        let gets_nothing = new.state == State::Active && new.speed == 0;
        if gets_nothing {
            let since = *self.quiet.entry(id.clone()).or_insert_with(Instant::now);
            if since.elapsed() >= self.patience.quiet {
                let best = old.done;
                self.trouble.entry(id.clone()).or_insert_with(|| Trouble {
                    best,
                    ..Default::default()
                });
            }
        } else {
            self.quiet.remove(&id);
        }
        // one the engine was just given again counts from nothing until it has read its notes
        if !new.state.finished() && new.speed == 0 && new.done < old.done {
            (new.done, new.total) = (old.done, old.total);
        }
        new.hold.clear();
        let stalled = self.trouble.contains_key(&id) && gets_nothing;
        match self.trouble.get(&id) {
            Some(_) if stalled => {
                new.state = State::Waiting;
                new.hold = self.hold_words().into();
            }
            Some(t) if new.state != State::Active || new.done > t.best => {
                // its turn comes later, it is paused, whole, or further than it ever was
                if new.state != State::Waiting {
                    self.trouble.remove(&id);
                }
            }
            _ => {}
        }
        let seen = |r: &Record| Record {
            done: r.done.min(1),
            speed: 0,
            ..r.clone()
        };
        let matters = seen(&new) != seen(&old);
        self.records[i] = new;
        matters
    }

    /// The engine gave it up.
    fn ended(&mut self, i: usize, new: Record, how: Ending) {
        let id = new.id.clone();
        // aria2-next forgets with it how far it came: it is told again
        self.records[i].path.clone_from(&new.path);
        let had = self.left(i);
        let _ = self.rpc.call("aria2.removeDownloadResult", vec![json!(id)]);
        if let Some(Left::Stored(store, had)) = had
            && self.goes_on
            && store.of(&id).is_none()
        {
            store.learn(&id, &had);
        }
        self.quiet.remove(&id);
        let t = self.trouble.get(&id).cloned().unwrap_or_default();
        let words = new.error.clone();
        self.records[i].done = self.records[i].done.max(new.done);
        self.drop_unmeasured(i);
        match how {
            Ending::Passing => self.again(i, &words),
            Ending::Refused if self.records[i].nexus.is_some() && t.links < 2 => {
                if let Some(n) = self.records[i].nexus.as_mut() {
                    n.expires = 0;
                }
                self.again(i, &words);
                self.now(&id);
            }
            Ending::Misfit if !t.begun_again => {
                if self.is_own_part(i) {
                    self.delete_files(i);
                } else {
                    // somebody else's unfinished file has the name
                    let path = free_name(Path::new(&self.records[i].path));
                    self.records[i].path = path.to_string_lossy().into_owned();
                }
                self.records[i].done = 0;
                self.again(i, &words);
                self.now(&id);
                if let Some(t) = self.trouble.get_mut(&id) {
                    t.begun_again = true;
                    t.best = 0;
                }
            }
            _ => self.fail(i, &words),
        }
    }

    /// No waiting for this try (one that was paused stays paused).
    fn now(&mut self, id: &str) {
        if let Some(t) = self.trouble.get_mut(id).filter(|t| t.at.is_some()) {
            t.at = Some(Instant::now());
        }
    }

    /// Time went by: whoever waited too long is over, whose time has come is given to the engine.
    pub(super) fn go_on(&mut self) {
        let passed = self.looked.elapsed();
        self.looked = Instant::now();
        if !self.waits() {
            return;
        }
        let was_online = std::mem::replace(&mut self.online, (self.patience.online)());
        let hold = self.hold_words();
        let mut over = vec![];
        for r in &mut self.records {
            let Some(t) = self.trouble.get_mut(&r.id) else {
                continue;
            };
            if t.loose && t.at.is_none() || r.hold.is_empty() {
                continue;
            }
            if self.online {
                t.waited += passed;
                if !was_online && t.loose && !r.wants_link {
                    (t.at, t.tries) = (Some(Instant::now()), 0);
                }
            }
            if [SERVER, INTERNET].contains(&r.hold.as_str()) && r.hold != hold {
                r.hold = hold.into();
            }
            let limit = match t.best {
                0 => self.patience.first,
                _ => self.patience.after,
            };
            if t.waited > limit {
                over.push(r.id.clone());
            }
        }
        for id in over {
            self.stop_in_engine(&id);
            if let Some(i) = self.at(&id) {
                let words = self.trouble.get(&id).map(|t| t.words.clone());
                let words = words.filter(|w| !w.is_empty());
                self.fail(i, words.as_deref().unwrap_or(NOT_REACHED));
            }
        }
        let now = Instant::now();
        let due = |t: &Trouble| t.loose && t.at.is_some_and(|at| at <= now);
        let due: HashSet<String> = (self.trouble.iter().filter(|(_, t)| due(t)))
            .map(|(id, _)| id.clone())
            .collect();
        // in the order of the list
        let ids: Vec<String> = self.records.iter().map(|r| r.id.clone()).collect();
        for id in ids.iter().filter(|id| due.contains(*id)) {
            if self.is_loose(id)
                && let Some(i) = self.at(id)
            {
                self.give(i);
            }
        }
    }

    /// Give one to the engine, under its own id: a new download, or one that goes on from what is on the disk.
    pub(super) fn give(&mut self, i: usize) {
        let id = self.records[i].id.clone();
        let Some(at) = self.requests.iter().position(|(g, _)| *g == id) else {
            return self.fail(i, "it cannot be started again");
        };
        if let Some(n) = &self.records[i].nexus
            && !n.link_works(now_s() as i64)
        {
            if self.records[i].wants_link {
                // the host had its time
                return self.again(i, "Nexus Mods did not answer");
            }
            self.loosen(i, self.patience.link, LINK);
            self.now_wants_link(i);
            return self.save();
        }
        if !self.ensure_engine() {
            // a new one says at once that it does not start
            let new = !self.trouble.contains_key(&id);
            return match new || self.engine.state == EngineState::NotFound {
                true => self.fail(i, NO_ENGINE),
                false => self.again(i, NO_ENGINE),
            };
        }
        let Some(mut opts) = self.place(i, at) else {
            // it was whole before the console looked
            let r = &mut self.records[i];
            (r.state, r.done, r.finished_at) = (State::Done, r.total, now_s());
            r.hold.clear();
            self.trouble.remove(&id);
            return self.save();
        };
        let id = if is_id(&id) { id } else { self.rename(i, at) };
        opts["gid"] = json!(id);
        let url = self.requests[at].1.url.clone();
        match self.rpc.call("aria2.addUri", vec![json!([url]), opts]) {
            Ok(_) => self.has_it(i),
            Err(RpcError::Aria2 { message, .. }) => {
                // the engine takes no id twice: then it has it already
                if self.rpc.call("aria2.tellStatus", vec![json!(id)]).is_ok() {
                    return self.has_it(i);
                }
                // the file's name, never the address: a signed link carries a key in its query
                let what = dl::file_of_url(&url);
                tracing::warn!(
                    "downloads: {what} was not added: {}",
                    dl::without_keys(&message)
                );
                self.fail(i, &dl::error_words("", &message));
            }
            Err(e) => {
                tracing::warn!("downloads: {} was not added: {e}", dl::file_of_url(&url));
                self.again(i, NO_ENGINE);
            }
        }
    }

    fn now_wants_link(&mut self, i: usize) {
        let at = Instant::now() + self.patience.link;
        let r = &mut self.records[i];
        (r.wants_link, r.hold) = (true, LINK.into());
        if let Some(t) = self.trouble.get_mut(&r.id) {
            t.at = Some(at);
        }
    }

    fn has_it(&mut self, i: usize) {
        let r = &mut self.records[i];
        r.state = State::Waiting;
        if let Some(t) = self.trouble.get_mut(&r.id) {
            (t.loose, t.at) = (false, None);
        }
        self.quiet.remove(&r.id);
        self.save();
    }

    fn rename(&mut self, i: usize, at: usize) -> String {
        let new = new_id();
        if let Some(t) = self.trouble.remove(&self.records[i].id) {
            self.trouble.insert(new.clone(), t);
        }
        self.records[i].id = new.clone();
        self.requests[at].0 = new.clone();
        new
    }

    /// The database of the console's own engine: in the folder its key names.
    fn own_store(&self) -> Store {
        Store(engine::state_beside(&self.key))
    }

    /// Every database that may know one of the records, the console's own first. A trial run reads the user's too.
    fn stores(&self) -> Vec<Store> {
        let users = Store(engine::state_beside(&key_beside(&self.registry, true)));
        let theirs = self.their_state.iter().cloned().map(Store);
        let mut all = vec![self.own_store(), users];
        all.extend(theirs.chain(left::usual_stores()));
        all.dedup();
        all
    }

    /// The unfinished file at the record's place, when it is the one this download wrote. aria2-next wrote it down by the
    /// id. With 1.37 the engine told how long its file is, and the notes beside it say the same; empty notes (the disk was
    /// full) are nobody's but the last writer's.
    fn left(&self, i: usize) -> Option<Left> {
        let r = &self.records[i];
        if r.path.is_empty() {
            return None;
        }
        let p = Path::new(&r.path);
        let known = |s: Store| {
            let found = s.of(&r.id).filter(|f| f.path == p)?;
            Some(Left::Stored(s, found))
        };
        if let Some(l) = self.stores().into_iter().find_map(known) {
            return Some(l);
        }
        let part = part_of(p).symlink_metadata();
        if r.total > 0 && part.is_ok_and(|m| m.is_file() && m.len() == r.total) {
            return Some(Left::Lost);
        }
        let empty = || notes_of(p).metadata().is_ok_and(|m| m.len() == 0);
        (r.total > 0 && (left::notes_total(p) == Some(r.total) || r.done > 0 && empty()))
            .then_some(Left::Notes)
    }

    fn is_own_part(&self, i: usize) -> bool {
        self.left(i).is_some()
    }

    /// Would somebody else's engine of this version go on with everything that is begun? It knows what it wrote itself,
    /// and 1.37 what has its notes; the console's own engine can be told the rest.
    pub(super) fn others_go_on(&self, version: &str) -> bool {
        let (next, own) = (left::keeps_state(version), self.own_store());
        let fits = |i: usize| match self.left(i) {
            None | Some(Left::Lost) => true,
            Some(Left::Notes) => !next,
            Some(Left::Stored(s, _)) => next && s != own,
        };
        (0..self.records.len())
            .filter(|&i| self.records[i].state != State::Done)
            .all(fits)
    }

    /// Let the engine that runs know what is there of its own unfinished file. False: it cannot go on with that.
    fn hand_over(&self, i: usize, found: Left) -> bool {
        let (r, next) = (&self.records[i], left::keeps_state(&self.engine.version));
        let p = Path::new(&r.path);
        match found {
            Left::Lost => false,
            Left::Notes if !next => left::notes_total(p).is_some(),
            Left::Stored(s, _) if self.engine.shared => next && s != self.own_store(),
            Left::Stored(s, _) if s == self.own_store() => next,
            Left::Stored(_, had) => next && self.own_store().learn(&r.id, &had),
            Left::Notes => {
                // from 1.37 to aria2-next: another name, the whole length, and the notes in the database
                let Some(had) = left::from_notes(p, &r.url).filter(|_| !self.engine.shared) else {
                    return false;
                };
                let longer = |f: std::fs::File| f.set_len(had.total);
                let file = std::fs::OpenOptions::new().write(true).open(p);
                let moved = !is_there(&part_of(p))
                    && file.and_then(longer).is_ok()
                    && self.own_store().learn(&r.id, &had)
                    && std::fs::rename(p, part_of(p)).is_ok();
                if moved {
                    let _ = std::fs::remove_file(notes_of(p));
                }
                moved
            }
        }
    }

    /// Where it goes on the disk. Its own unfinished file is gone on with; any other file of the name, whole or not,
    /// stays what it is and this one gets a name beside it. None: its own file is there and whole.
    fn place(&mut self, i: usize, at: usize) -> Option<Value> {
        let r = &self.records[i];
        let (dir, mut o) = add_options(&self.requests[at].1, &self.settings.folder);
        let path = if r.path.is_empty() {
            // the name the engine will most likely come to
            let name = match self.requests[at].1.file_name.as_str() {
                "" => dl::file_of_url(&self.requests[at].1.url),
                n => n.to_string(),
            };
            let p = dir.join(dl::safe_name(&name));
            if !is_begun(&engines_name(&p)) {
                return Some(o);
            }
            free_name(&p)
        } else {
            let p = PathBuf::from(&r.path);
            let found = self.left(i);
            if found.is_some() || self.is_own_unmeasured(i) {
                if !found.is_some_and(|l| self.hand_over(i, l)) {
                    // nothing the engine can go on from: it is begun again in the same place
                    self.delete_files(i);
                    self.records[i].done = 0;
                }
                p
            } else if self.is_own_whole(i) {
                return None;
            } else {
                // from here on it is another file than the one it had
                let p = free_name(&p);
                self.records[i].path = p.to_string_lossy().into_owned();
                self.records[i].done = 0;
                p
            }
        };
        if let (Some(d), Some(n)) = (path.parent(), path.file_name()) {
            o["dir"] = json!(d.to_string_lossy());
            o["out"] = json!(n.to_string_lossy());
        }
        Some(o)
    }

    /// The server does not say how long the file is, and the engine makes no notes then. No longer than what came: not a
    /// file that somebody else put there since.
    fn is_own_unmeasured(&self, i: usize) -> bool {
        let r = &self.records[i];
        let p = Path::new(&r.path);
        let len = bytes_of(p).symlink_metadata().map(|m| m.len());
        r.done > 0 && r.total == 0 && !is_there(&notes_of(p)) && len.is_ok_and(|l| l <= r.done)
    }

    /// The engine let go of it just now, and without a length nothing can be gone on with: what came goes away while it is
    /// certain whose it is (the engine may have begun it again by itself, and count less than there is).
    fn drop_unmeasured(&mut self, i: usize) {
        let r = &mut self.records[i];
        let p = Path::new(&r.path);
        if r.done > 0 && r.total == 0 && !r.path.is_empty() && !is_there(&notes_of(p)) {
            let _ = std::fs::remove_file(bytes_of(p));
            r.done = 0;
        }
    }

    /// It was finished before the console could see it: bytes came, nothing says that some are missing, and the length is
    /// right.
    fn is_own_whole(&self, i: usize) -> bool {
        let r = &self.records[i];
        let p = Path::new(&r.path);
        let len = p.symlink_metadata().map(|m| m.len());
        r.done > 0 && r.total > 0 && !is_begun(p) && len.is_ok_and(|l| l == r.total)
    }

    /// Delete what a download wrote: its file and the engine's notes, only in the folder it was to go to, only when they
    /// are its own (a waiting one owns no file: its planned name may be a finished file of the same name), and never a
    /// file another record owns.
    pub(super) fn delete_files(&self, i: usize) {
        let r = &self.records[i];
        let path = PathBuf::from(&r.path);
        let others = |o: &Record| o.id != r.id && !o.path.is_empty() && o.path == r.path;
        let ours = path.starts_with(&self.settings.folder)
            || (!r.dir.is_empty() && path.parent() == Some(Path::new(&r.dir)));
        let wrote = self.is_own_part(i) || self.is_own_whole(i) || self.is_own_unmeasured(i);
        if !r.path.is_empty() && wrote && ours && !self.records.iter().any(others) {
            let _ = std::fs::remove_file(bytes_of(&path));
            let _ = std::fs::remove_file(notes_of(&path));
        }
    }

    /// The engine stops it and forgets it; what it got stays on the disk.
    fn stop_in_engine(&mut self, id: &str) {
        if self.is_loose(id) || self.engine.state != EngineState::Ok {
            return;
        }
        let _ = self.rpc.call("aria2.forceRemove", vec![json!(id)]);
        let end = Instant::now() + Duration::from_secs(2);
        while Instant::now() < end
            && self
                .rpc
                .call("aria2.tellStatus", vec![json!(id), json!(["status"])])
                .is_ok_and(|st| text(&st, "status") == "active")
        {
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = self.rpc.call("aria2.removeDownloadResult", vec![json!(id)]);
    }

    /// The console closes: one that gets nothing is not left to an engine nobody looks after, and a paused one does not
    /// keep the console's own engine there. The next run goes on with them.
    pub(super) fn take_back_resting(&mut self) {
        let ours = self.engine.ours;
        let rests = |r: &Record| !r.hold.is_empty() || (ours && r.state == State::Paused);
        let resting: Vec<String> = (self.records.iter())
            .filter(|r| !r.state.finished() && rests(r))
            .map(|r| r.id.clone())
            .collect();
        for id in resting {
            self.stop_in_engine(&id);
        }
        self.save();
    }

    // ---- what the host asks

    pub(super) fn pause(&mut self, id: &str) {
        if !self.is_loose(id) && self.ensure_engine() && !self.is_loose(id) {
            // it may have failed in this very moment: then it is not tried again
            self.to_pause.insert(id.into());
            let _ = self.rpc.call("aria2.pause", vec![json!(id)]);
        }
        if self.is_loose(id)
            && let Some(i) = self.at(id)
        {
            self.records[i].state = State::Paused;
            self.trouble.remove(id);
            self.loosen(i, Duration::ZERO, "");
            self.save();
        }
    }

    pub(super) fn resume(&mut self, id: &str) {
        let Some(i) = self.at(id) else { return };
        self.to_pause.remove(id);
        if !self.is_loose(id) && self.ensure_engine() && !self.is_loose(id) {
            let _ = self.rpc.call("aria2.unpause", vec![json!(id)]);
        }
        if self.is_loose(id) && self.records[i].state == State::Paused {
            self.from_here(i);
        }
    }

    /// At once and with new patience.
    fn from_here(&mut self, i: usize) {
        let r = &mut self.records[i];
        r.state = State::Waiting;
        self.trouble.remove(&r.id);
        self.to_pause.remove(&r.id);
        self.loosen(i, Duration::ZERO, "");
        if let Some(t) = self.trouble.get_mut(&self.records[i].id) {
            t.at = Some(Instant::now());
        }
        self.idle_since = None;
        // the host sees that it is tried, however soon it fails again
        self.emit();
        self.give(i);
    }

    pub(super) fn pause_all(&mut self) {
        if self.tell_all("aria2.pauseAll") {
            self.paused_all = true;
            let ids = self.unfinished().into_iter().map(|i| &self.records[i].id);
            let held: Vec<String> = ids.filter(|id| !self.is_loose(id)).cloned().collect();
            self.to_pause.extend(held);
            for id in self.loose_ones(|s| s != State::Paused) {
                self.pause(&id);
            }
        }
    }

    pub(super) fn resume_all(&mut self) {
        if self.tell_all("aria2.unpauseAll") {
            self.paused_all = false;
            self.to_pause.clear();
            for id in self.loose_ones(|s| s == State::Paused) {
                self.resume(&id);
            }
        }
    }

    /// An engine that does not run has none of them: it is not started for this.
    fn tell_all(&mut self, what: &str) -> bool {
        self.engine.state != EngineState::Ok
            || self.ensure_engine() && self.rpc.call(what, vec![]).is_ok()
    }

    fn loose_ones(&self, state: fn(State) -> bool) -> Vec<String> {
        self.unfinished()
            .into_iter()
            .map(|i| &self.records[i])
            .filter(|r| self.is_loose(&r.id) && state(r.state))
            .map(|r| r.id.clone())
            .collect()
    }

    /// A failed one again, in its own row, from what it has.
    pub(super) fn retry(&mut self, id: &str) {
        let Some(i) = self.at(id) else { return };
        if self.records[i].state != State::Failed {
            return;
        }
        if self.engine.state == EngineState::Ok {
            let _ = self.rpc.call("aria2.removeDownloadResult", vec![json!(id)]);
        }
        self.paused_all = false;
        self.from_here(i);
    }

    /// The host got a new address for a file of Nexus Mods.
    pub(super) fn link(&mut self, id: &str, url: String, expires: i64) {
        let Some(i) = self.at(id) else { return };
        let r = &mut self.records[i];
        if r.state == State::Done {
            return;
        }
        if let Some((_, req)) = self.requests.iter_mut().find(|(g, _)| g == id) {
            req.url = url;
        }
        if let Some(n) = r.nexus.as_mut() {
            n.expires = expires;
        }
        r.wants_link = false;
        if r.state == State::Failed {
            return self.retry(id);
        }
        match self.trouble.get_mut(id) {
            Some(t) if t.loose && t.at.is_some() => {
                t.links += 1;
                // the host sees that this wish is over: the new address may be refused as fast, and be wished for again
                self.emit();
                self.give(i);
            }
            Some(t) if t.loose => self.save(),
            // the engine has it, under the old address (giving it another one on the way ends the engine: aria2 1.37)
            _ => {
                self.stop_in_engine(id);
                match self.records[i].state {
                    State::Paused => {
                        self.loosen(i, Duration::ZERO, "");
                        self.save();
                    }
                    _ => self.from_here(i),
                }
            }
        }
    }

    /// The host got none. `later`: there may be one in a while.
    pub(super) fn no_link(&mut self, id: &str, words: &str, later: bool) {
        let Some(i) = self.at(id).filter(|&i| self.records[i].wants_link) else {
            return;
        };
        match later {
            true => self.again(i, words),
            false => self.fail(i, words),
        }
    }
}
