//! Which figures there are and which one is the user's: the look that is kept, the ready-made ones,
//! the files of his folder, the form. Pure data; what has to be read or written comes out as jobs.
use crate::builtin;
use crate::choices::{Look, Own, Row, Rows, SLOT, Saved, Use, parse_past, past_id};
use crate::host::Job;
use crate::presets::{self, Preset};
use crate::refused::Refused;
use crate::still::Spec;
use std::collections::HashMap;

/// files of the folder that are offered
pub const FILES: usize = 12;
/// the tee in the colours of the user's most played game (row, choice); its row is also the name of the
/// slot its cloth is coloured by
pub const FAN: (&str, &str) = ("top", "fan");
/// the slot of its trim
const TRIM: &str = "top2";
/// seconds a press of the user covers: one thing a theme does because of it
pub const PRESS: f64 = 5.0;
/// seconds between two things a theme may do
pub const ONCE: f64 = 1.0;

/// A file in the user's folder, newest first in the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnFile {
    /// a number made of its name: what themes and look.toml call it
    pub id: String,
    /// its name without the ending, made safe to show
    pub label: String,
    /// size and time, so that a file that was replaced is read again
    pub stamp: u64,
}

/// What a file says about itself.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileSays {
    pub name: String,
    pub credit: String,
}

/// What came of `choose`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chose {
    /// not allowed, or there is no such figure
    Nothing,
    /// the app asks "Replace your figure?" in its own box and calls `answer`
    Ask,
    Done,
    /// the file is being looked at first
    Later,
}

/// An entry of `Avatar.presets` or `Avatar.own`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: String,
    pub label: String,
}

/// A row of the form as the settings page shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormRow {
    pub id: String,
    pub label: String,
    pub choices: Vec<Entry>,
    /// the chosen one; none when it is a colour that is not in the list
    pub chosen: Option<usize>,
}

/// One sentence for the user, with the name he gave the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub label: String,
    pub text: &'static str,
}

/// The look as it is drawn: a fan tee has the colours of the user's game, whatever the row of colours says.
/// Only a trim that he chose himself stays. Never kept: the game may be another one tomorrow.
pub fn tinted(rows: &Rows, mut l: Look, fan: Option<&[String; 2]>) -> Look {
    let on = l.0.get(FAN.0).is_some_and(|c| c == FAN.1);
    let Some([cloth, trim]) = fan.filter(|_| on) else {
        return l;
    };
    let his = |r: &Row| r.slot == TRIM && rows.chosen(&l, &r.id) != Some(r.usual);
    let own = rows.rows.iter().any(his);
    l.0.insert(format!("{SLOT}{}", FAN.0), cloth.clone());
    if !own {
        l.0.insert(format!("{SLOT}{TRIM}"), trim.clone());
    }
    l
}

#[derive(Clone, Debug, Default)]
pub struct Cast {
    saved: Saved,
    draft: Option<Look>,
    /// what the form showed when it opened
    opened: Option<Look>,
    set: u32,
    files: Vec<OwnFile>,
    says: HashMap<String, Result<FileSays, Refused>>,
    /// a ready-made figure that waits for the user's yes
    asked: Option<Preset>,
    /// a file that is taken if it can be read
    wanted: Option<String>,
    /// look.toml has been read; before that nothing is written over it
    known: bool,
    pressed: Option<f64>,
    did: Option<f64>,
    chosen: bool,
    messages: Vec<Message>,
    /// (row, choice) that the user has yet to earn: it is shown, not given ([`Cast::lock`])
    shut: Vec<(String, String)>,
    /// the two colours of the fan tee ([`Cast::fan`])
    fan: Option<[String; 2]>,
    pub jobs: Vec<Job>,
}

impl Cast {
    pub fn new() -> Cast {
        Cast::default()
    }

    fn rows(&self) -> &'static Rows {
        builtin::rows()
    }

    // ---- which figure is meant

    /// What a figure's name stands for; none = there is no such figure.
    pub fn spec(&self, figure: &str) -> Option<Spec> {
        if figure == "me" {
            return Some(self.me());
        }
        if let Some(id) = figure.strip_prefix("preset:") {
            return self.preset(id).map(|mut p| {
                p.look = tinted(self.rows(), p.look, self.fan.as_ref());
                p.spec()
            });
        }
        if let Some(i) = parse_past(figure) {
            let p = self.saved.past.get(i)?;
            return Some(self.wears(p.look.clone()));
        }
        if let Some(id) = figure.strip_prefix("file:") {
            return match (self.file(id), self.says.get(id)) {
                (None, _) => None,
                (_, Some(Err(_))) => Some(Spec::nobody()),
                (Some(f), _) => Some(Spec::file(&f.id, f.stamp)),
            };
        }
        let (row, choice) = figure.strip_prefix("try:")?.split_once('=')?;
        // under a hat most hair and most glasses look the same: what is tried on the head is shown without one
        let mut l = self.look();
        if row.starts_with("hair") || row == "glasses" {
            l = self.rows().with(&l, "hat", "none").unwrap_or(l);
        }
        self.rows().with(&l, row, choice).map(|l| self.wears(l))
    }

    /// a ready-made figure, without what the user has yet to earn
    fn preset(&self, id: &str) -> Option<Preset> {
        let mut p = presets::find(self.rows(), id)?;
        p.look = self.rows().without(&p.look, &self.shut);
        Some(p)
    }

    /// the built-in figure in a look
    fn wears(&self, l: Look) -> Spec {
        Spec::look(tinted(self.rows(), l, self.fan.as_ref()))
    }

    fn file(&self, id: &str) -> Option<&OwnFile> {
        self.files.iter().find(|f| f.id == id)
    }

    fn good(&self, id: &str) -> bool {
        self.file(id).is_some() && !matches!(self.says.get(id), Some(Err(_)))
    }

    /// the newest file that has not turned out to be broken
    fn newest(&self) -> Option<&OwnFile> {
        self.files.iter().find(|f| self.good(&f.id))
    }

    /// the file that is the user's figure
    fn my_file(&self) -> Option<String> {
        match &self.saved.now.used {
            Use::Look => None,
            Use::File(id) if self.file(id).is_some() => Some(id.clone()),
            // the file has gone: like nobody having chosen
            Use::File(_) | Use::Newest | Use::None => self.newest().map(|f| f.id.clone()),
        }
    }

    fn me(&self) -> Spec {
        if let Some(d) = &self.draft {
            return self.wears(d.clone());
        }
        let mine = self.my_file().filter(|id| self.good(id));
        match (&self.saved.now.used, mine.and_then(|id| self.file(&id))) {
            (Use::Look, _) => self.wears(self.saved.now.look.clone()),
            (_, Some(f)) => Spec::file(&f.id, f.stamp),
            _ => Spec::nobody(),
        }
    }

    /// `Avatar.source`
    pub fn source(&self) -> &'static str {
        match (&self.saved.now.used, self.my_file()) {
            (Use::Look, _) => "builtin",
            (_, Some(_)) => "file",
            _ => "none",
        }
    }

    /// `Avatar.name` and `Avatar.credit`: what the user's file says about itself
    pub fn says(&self) -> FileSays {
        match self.my_file().and_then(|id| self.says.get(&id).cloned()) {
            Some(Ok(s)) => s,
            _ => FileSays::default(),
        }
    }

    /// the look that the form and `try:` begin with
    pub fn look(&self) -> Look {
        match (&self.draft, &self.saved.now.used) {
            (Some(d), _) => d.clone(),
            (None, Use::Look) => self.saved.now.look.clone(),
            _ => self.rows().usual(),
        }
    }

    // ---- lists

    /// `Avatar.presets`: the ten of the set that is shown, at the start the first ten hand-made ones
    pub fn presets(&self) -> Vec<Entry> {
        presets::set(self.rows(), self.set)
            .into_iter()
            .map(|p| Entry {
                id: format!("preset:{}", p.id),
                label: p.label,
            })
            .collect()
    }

    /// `Avatar.own`: the user's figure, then the looks he made and saved ("past:<n>", newest
    /// first, at most `PAST`, the one in use not again), then his files (the one that is his figure only once)
    pub fn own(&self) -> Vec<Entry> {
        let mine = self.my_file();
        let file = mine.as_deref().and_then(|id| self.file(id));
        let mut v = vec![Entry {
            id: "me".into(),
            label: file.map(|f| f.label.clone()).unwrap_or_default(),
        }];
        let in_use = (self.saved.now.used == Use::Look).then_some(&self.saved.now.look);
        v.extend(
            self.saved
                .past
                .iter()
                .enumerate()
                .filter(|(_, p)| Some(&p.look) != in_use)
                .map(|(i, p)| Entry {
                    id: past_id(i),
                    label: day(p.when),
                }),
        );
        let others = self.files.iter().filter(|f| Some(&f.id) != mine.as_ref());
        v.extend(others.map(|f| Entry {
            id: format!("file:{}", f.id),
            label: f.label.clone(),
        }));
        v
    }

    /// Every look the user made and saved, the one in use too ("past:<n>", newest first, at most
    /// `PAST`): the line-up of past creations
    pub fn past(&self) -> Vec<Entry> {
        self.saved
            .past
            .iter()
            .enumerate()
            .map(|(i, p)| Entry {
                id: past_id(i),
                label: day(p.when),
            })
            .collect()
    }

    /// Drops a look of `past()` from the list; the figure in use stays as it is.
    pub fn forget(&mut self, id: &str) -> bool {
        let Some(i) = parse_past(id) else {
            return false;
        };
        if !self.known || !self.saved.forget(i) {
            return false;
        }
        self.jobs.push(Job::Save(self.saved.text()));
        true
    }

    pub fn files(&self) -> &[OwnFile] {
        &self.files
    }

    /// why a file is not taken, for the settings
    pub fn refused(&self, id: &str) -> Option<&'static str> {
        match self.says.get(id) {
            Some(Err(e)) => Some(e.sentence()),
            _ => None,
        }
    }

    // ---- what a theme may do alone: one thing for each press of the user, and at most one a
    // second

    /// the user pressed something (the app calls it wherever it calls `Hub::note_accept`)
    pub fn press(&mut self, now: f64) {
        self.pressed = Some(now);
    }

    /// May a theme act now? Uses the press up. Also for `Themes.open-user-folder`.
    pub fn may(&mut self, now: f64) -> bool {
        let pressed = self.pressed.is_some_and(|t| now - t <= PRESS);
        let soon = self.did.is_some_and(|t| now - t < ONCE);
        if !pressed || soon {
            return false;
        }
        self.pressed = None;
        self.did = Some(now);
        true
    }

    /// `Avatar.choose`
    pub fn choose(&mut self, id: &str, now: f64) -> Chose {
        if !self.may(now) {
            return Chose::Nothing;
        }
        self.take(id)
    }

    /// The same from the app's own settings, where the user himself has pressed.
    pub fn take(&mut self, id: &str) -> Chose {
        if !self.known {
            return Chose::Nothing;
        }
        if let Some(p) = id.strip_prefix("preset:").and_then(|p| self.preset(p)) {
            let his = match self.saved.now.used {
                Use::Look => self.saved.now.made,
                _ => self.my_file().is_some(),
            };
            if his {
                self.asked = Some(p);
                return Chose::Ask;
            }
            self.set_preset(p);
            return Chose::Done;
        }
        if let Some(p) = parse_past(id).and_then(|i| self.saved.past.get(i)) {
            let look = p.look.clone();
            self.keep(Own {
                used: Use::Look,
                made: true,
                look,
            });
            self.chosen = true;
            return Chose::Done;
        }
        if id == "newest" {
            self.keep(Own {
                used: Use::Newest,
                made: false,
                look: self.saved.now.look.clone(),
            });
            return Chose::Done;
        }
        let Some(f) = id.strip_prefix("file:").filter(|f| self.file(f).is_some()) else {
            return Chose::Nothing;
        };
        match self.says.get(f) {
            Some(Ok(_)) => {
                self.set_file(f.to_string());
                Chose::Done
            }
            Some(Err(e)) => {
                let e = *e;
                self.tell(f, e);
                Chose::Nothing
            }
            None => {
                self.wanted = Some(f.to_string());
                self.jobs.push(Job::Check(f.to_string()));
                Chose::Later
            }
        }
    }

    /// the user's answer to "Replace your figure?"
    pub fn answer(&mut self, yes: bool) -> bool {
        match self.asked.take().filter(|_| yes) {
            Some(p) => {
                self.set_preset(p);
                true
            }
            None => false,
        }
    }

    /// `Avatar.more-presets`: the next ten; the hand-made ones that are left come first, then made ones
    pub fn more(&mut self, now: f64) -> bool {
        if !self.may(now) {
            return false;
        }
        self.set = self.set.wrapping_add(1) % 1_000_000;
        true
    }

    fn set_preset(&mut self, p: Preset) {
        self.keep(Own {
            used: Use::Look,
            made: false,
            look: p.look,
        });
        self.chosen = true;
    }

    fn set_file(&mut self, id: String) {
        self.keep(Own {
            used: Use::File(id),
            made: false,
            look: self.saved.now.look.clone(),
        });
        self.chosen = true;
    }

    fn keep(&mut self, now: Own) -> bool {
        if self.saved.now == now {
            return false;
        }
        self.saved.before = Some(std::mem::replace(&mut self.saved.now, now));
        self.jobs.push(Job::Save(self.saved.text()));
        true
    }

    /// Is there a figure to go back to?
    /// Test and bench support.
    pub fn can_undo(&self) -> bool {
        self.saved.before.is_some()
    }

    /// The figure before this one comes back; once.
    pub fn undo(&mut self) -> bool {
        match self.saved.before.take() {
            Some(b) => {
                self.saved.now = b;
                self.jobs.push(Job::Save(self.saved.text()));
                true
            }
            None => false,
        }
    }

    /// Was a figure chosen since the last time this was asked? (It cheers.)
    pub fn chosen(&mut self) -> bool {
        std::mem::take(&mut self.chosen)
    }

    pub fn messages(&mut self) -> Vec<Message> {
        std::mem::take(&mut self.messages)
    }

    fn tell(&mut self, id: &str, e: Refused) {
        let label = self.file(id).map(|f| f.label.clone()).unwrap_or_default();
        if self.messages.len() < 8 {
            self.messages.push(Message {
                label,
                text: e.sentence(),
            });
        }
    }

    // ---- the form

    /// The rows of the form, each with the choice it has. While the form is open, "me" is what it shows.
    pub fn form(&self) -> Vec<FormRow> {
        let l = self.look();
        self.rows()
            .rows
            .iter()
            .map(|r| FormRow {
                id: r.id.clone(),
                label: r.label.clone(),
                choices: r
                    .choices
                    .iter()
                    .map(|c| Entry {
                        id: c.id.clone(),
                        label: c.label.clone(),
                    })
                    .collect(),
                chosen: self.rows().chosen(&l, &r.id),
            })
            .collect()
    }

    pub fn form_open(&mut self) {
        if self.draft.is_none() {
            self.draft = Some(self.look());
            self.opened = self.draft.clone();
        }
    }

    /// What the user has yet to earn, as (row, choice). Random and the ready-made figures do without it and
    /// `form_set` refuses it; `try:` shows it, and a look that has it on keeps it.
    pub fn lock(&mut self, shut: Vec<(String, String)>) {
        self.shut = shut;
    }

    /// Would `form_set` refuse this because it has yet to be earned? Not what is worn already, here or in the
    /// look in use: that can be put back on.
    pub fn shut(&self, row: &str, choice: &str) -> bool {
        let on = |l: &Look| l.0.get(row).is_some_and(|c| c == choice);
        self.shut.iter().any(|(r, c)| r == row && c == choice)
            && !on(&self.look())
            && !(self.saved.now.used == Use::Look && on(&self.saved.now.look))
    }

    /// The colours of the fan tee, "#rrggbb" each: its cloth and its trim. None: the tee as it was made.
    pub fn fan(&mut self, colours: Option<[String; 2]>) {
        self.fan = colours;
    }

    pub fn form_set(&mut self, row: &str, choice: &str) -> bool {
        if self.shut(row, choice) {
            return false;
        }
        match self.rows().with(&self.look(), row, choice) {
            Some(l) => {
                self.draft = Some(l);
                true
            }
            None => false,
        }
    }

    pub fn form_random(&mut self, seed: u64) {
        let any = self.rows().random(seed);
        self.draft = Some(self.rows().without(&any, &self.shut));
    }

    pub fn form_reset(&mut self) {
        self.draft = Some(self.rows().usual());
    }

    /// Has the form something that is not kept yet? Where the figure in use is no look of the form (a file of the user's own,
    /// or none), that is what was changed since it opened: only to look at the form keeps the file.
    pub fn form_changed(&self) -> bool {
        let kept = match self.saved.now.used {
            Use::Look => Some(&self.saved.now.look),
            _ => self.opened.as_ref(),
        };
        self.draft.is_some() && self.draft.as_ref() != kept
    }

    /// Save: the figure is the user's own from now on, and one of the looks he made.
    pub fn form_save(&mut self) -> bool {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        self.form_save_at(now)
    }

    /// The same, saved at `when` (seconds since 1970).
    pub fn form_save_at(&mut self, when: u64) -> bool {
        if !self.known || self.draft.is_none() {
            return false;
        }
        let look = self.rows().clean(&self.look());
        let new = self.saved.remember(&look, when);
        let kept = self.keep(Own {
            used: Use::Look,
            made: true,
            look,
        });
        if new && !kept {
            self.jobs.push(Job::Save(self.saved.text()));
        }
        true
    }

    pub fn form_close(&mut self) {
        self.draft = None;
        self.opened = None;
    }

    // ---- what the worker found

    /// the folder's files (newest first) and what look.toml says
    pub fn folder(&mut self, files: Vec<OwnFile>, look: Option<Saved>) {
        // a file that was replaced is looked at again
        let old: HashMap<String, u64> =
            self.files.iter().map(|f| (f.id.clone(), f.stamp)).collect();
        self.says.retain(|id, _| {
            files
                .iter()
                .any(|f| f.id == *id && old.get(id) == Some(&f.stamp))
        });
        self.files = files;
        self.files.truncate(FILES);
        if !self.known {
            self.saved = look.unwrap_or_default();
            self.known = true;
        }
        if let Some(id) = self.my_file().filter(|id| !self.says.contains_key(id)) {
            self.jobs.push(Job::Check(id));
        }
    }

    pub fn checked(&mut self, id: &str, result: Result<FileSays, Refused>) {
        if self.file(id).is_none() {
            return;
        }
        // it could not be drawn a moment ago: that it can be read does not make it any better
        if result.is_ok() && matches!(self.says.get(id), Some(Err(_))) {
            return;
        }
        let ok = result.is_ok();
        let mine = self.my_file().as_deref() == Some(id);
        let first = self.says.insert(id.to_string(), result.clone()) != Some(result.clone());
        if self.wanted.as_deref() == Some(id) {
            self.wanted = None;
            match result {
                Ok(_) => self.set_file(id.to_string()),
                Err(e) => self.tell(id, e),
            }
        } else if let (Err(e), true, true) = (result, first, mine) {
            self.tell(id, e);
        }
        if !ok
            && first
            && let Some(next) = self
                .my_file()
                .filter(|n| n != id && !self.says.contains_key(n))
        {
            // the newest one is broken: the next newest
            self.jobs.push(Job::Check(next));
        }
    }

    /// a figure could not be drawn
    pub fn failed(&mut self, spec: &Spec, e: Refused) {
        if let crate::loaded::FileKey::User(id, stamp) = &spec.file
            && self.file(id).is_some_and(|f| f.stamp == *stamp)
        {
            let id = id.clone();
            self.checked(&id, Err(e));
        }
    }

    pub fn saved(&mut self, ok: bool) {
        if !ok && self.messages.len() < 8 {
            self.messages.push(Message {
                label: String::new(),
                text: "The figure could not be saved.",
            });
        }
    }
}

/// "3 Dec 2026" for a past look of `Avatar.own`; "Earlier" when the day is not known.
fn day(when: u64) -> String {
    if when == 0 {
        return "Earlier".into();
    }
    // days to a date in the proleptic Gregorian calendar (H. Hinnant's civil_from_days). The same
    // algorithm as `lco_base::civil_from_days`; this crate depends on no lco-* crate, so it keeps its copy.
    let z = (when / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    format!("{d} {} {y}", MONTHS[(m - 1) as usize])
}

#[cfg(test)]
mod day_tests {
    use super::day;

    #[test]
    fn known_days() {
        assert_eq!(day(0), "Earlier");
        assert_eq!(day(86_400), "2 Jan 1970");
        assert_eq!(day(951_782_400), "29 Feb 2000");
        assert_eq!(day(4_107_542_400), "1 Mar 2100");
    }
}
