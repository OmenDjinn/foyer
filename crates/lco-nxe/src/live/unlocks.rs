//! What of the avatar editor has to be earned (`lco_core::avatar_unlocks` has the rules and their words): the facts
//! from the library, the file beside the looks, the locks for the figures' host, and the colours of the fan tee.
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::live::notices::Comes;
use lco_avatar::cast::{Cast, FAN};
use lco_core::avatar_unlocks::{self as rules, Facts, Lock, Played, RULES, Rule};
use lco_core::avatar_wear::covered_whole;
use lco_core::cover_colours::{Rgb, cover_colours, from_one};
use lco_core::notices::{self as nt, Told};
use std::sync::{Arc, Mutex, PoisonError};

/// the game whose colours the fan tee has
#[derive(Clone, Debug, PartialEq)]
struct Fan {
    id: i64,
    name: String,
    /// its cloth and its trim, "#rrggbb"
    colours: [String; 2],
}

pub(super) struct Unlocks {
    /// [`RULES`]; the tests put in rules about items that are in the pack today
    pub(super) rules: Cell<&'static [Rule]>,
    /// [`FAN`]; the tests put in a top that is in the pack today
    tee: Cell<(&'static str, &'static str)>,
    /// what was earned; `None` until the file could be read
    earned: RefCell<Option<BTreeSet<String>>>,
    /// earned in this run and not in the file yet: every check tries again to write it
    owed: Arc<Mutex<BTreeSet<String>>>,
    locks: RefCell<Vec<Lock>>,
    fan: RefCell<Option<Fan>>,
    /// earned since the last look, for a theme that tells of it (`[notices] awards`, 1.49)
    news: RefCell<Vec<Rule>>,
}

impl Default for Unlocks {
    fn default() -> Self {
        Unlocks {
            // the tests of this crate read the library of whoever runs them: no rule until a test sets its own
            rules: Cell::new(if cfg!(test) { &[] } else { &RULES }),
            tee: Cell::new(FAN),
            earned: Default::default(),
            owed: Default::default(),
            locks: Default::default(),
            fan: Default::default(),
            news: Default::default(),
        }
    }
}

/// Where a step of `d` from `at` goes in a row whose choices are `open` or not. Nothing is locked: one on and round the
/// end, as in every other row (a row of one choice stays where it is). Else to the next open one; `None` when all the
/// others are locked.
pub(super) fn next_open(at: i64, d: i64, open: &[bool]) -> Option<usize> {
    let k = open.len() as i64;
    if !open.contains(&false) {
        return (k > 0).then(|| (at + d).rem_euclid(k) as usize);
    }
    (1..k)
        .map(|n| (at + d.signum() * n).rem_euclid(k))
        .find(|&i| i != at && open[i as usize])
        .map(|i| i as usize)
}

/// Has the pack this item, and can it be locked at all? A row's usual choice cannot: it is what one gets instead.
fn there(row: &str, choice: &str) -> bool {
    lco_avatar::builtin::rows()
        .row(row)
        .is_some_and(|r| r.at(choice).is_some_and(|i| i != r.usual))
}

fn hex([r, g, b]: Rgb) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn still_owed(owed: &Mutex<BTreeSet<String>>) -> std::sync::MutexGuard<'_, BTreeSet<String>> {
    owed.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Live {
    /// Holds the rules against what the library and the clock say now. It runs after the library was read (so a tenth
    /// favourite counts at once), when the figures' host stands, and when the editor opens. As long as the pack has
    /// none of the items it does nothing at all. A file that could not be read or written is tried again here.
    /// Says whether the editor has something else to say now.
    pub(super) fn unlocks_check(&self) -> bool {
        let u = &self.unlocks;
        let all = u.rules.get();
        let tee = u.tee.get();
        let fan = there(tee.0, tee.1);
        if !fan && !all.iter().any(|r| there(r.row, r.choice)) {
            return false;
        }
        let said = || (u.locks.borrow().clone(), u.fan.borrow().clone());
        let was = said();
        let facts = self.unlock_facts();
        let dir = self.home.join("avatars");
        // what is earned is news once there is a file: nobody hears at the first start of all they had played before. That first look
        // waits for the library
        let first = self.awards_on() && !all.is_empty() && !dir.join(rules::FILE).exists();
        let begin = first && facts.played.is_some();
        let mut news = vec![];
        // before the file is read: a name leaves this set only after it is in the file
        let mut owed = still_owed(&u.owed).clone();
        {
            let mut e = u.earned.borrow_mut();
            if e.is_none() {
                match rules::load(&dir) {
                    Ok(l) => *e = Some(l),
                    Err(x) => tracing::warn!("{}: {x}", dir.join(rules::FILE).display()),
                }
            }
            // not read yet: what this run knows
            let mut earned = e.clone().unwrap_or_default();
            earned.extend(owed.iter().cloned());
            let new = match first && !begin {
                true => vec![],
                false => rules::newly(all, &facts, &earned, there),
            };
            if self.awards_on() && !first && e.is_some() {
                news.extend(all.iter().filter(|r| new.contains(&r.key())).copied());
            }
            earned.extend(new.iter().cloned());
            *u.locks.borrow_mut() = rules::locks(all, &facts, &earned, there);
            owed.extend(new);
            if let Some(e) = e.as_mut() {
                *e = earned;
            }
        }
        // a clock that a test has stopped earns nothing for good
        if (!owed.is_empty() || begin) && std::env::var_os(lco_base::clock::FROZEN_ENV).is_none() {
            still_owed(&u.owed).extend(owed.iter().cloned());
            let left = u.owed.clone();
            std::thread::spawn(move || {
                let names: Vec<String> = owed.into_iter().collect();
                let kept = match begin {
                    true => rules::begin(&dir, &names),
                    false => rules::keep(&dir, &names),
                };
                match kept {
                    Ok(_) => still_owed(&left).retain(|k| !names.contains(k)),
                    Err(e) => tracing::warn!("{}: {e}", dir.join(rules::FILE).display()),
                }
            });
        }
        u.news.borrow_mut().extend(news);
        if fan {
            self.fan_look();
        }
        self.unlocks_tell();
        said() != was
    }

    /// Once a second (1.49): what was earned is told, once the start is over and nothing plays in front of the console.
    pub(super) fn unlocks_news(self: &Rc<Live>) {
        if self.unlocks.news.borrow().is_empty()
            || self.get("Lco", "starting") == b(true)
            || self.intro_on()
            || self.attract_on()
        {
            return;
        }
        for r in self.unlocks.news.take() {
            let pack = lco_avatar::builtin::rows().row(r.row);
            let Some((row, at)) = pack.and_then(|p| Some((p, p.at(r.choice)?))) else {
                continue;
            };
            let what = rules::item(&row.label, &row.choices[at].label);
            let t = Told::of(nt::AWARD, &r.need.met(), &format!("{what} earned"));
            self.notice_came(t.opens("nav.figures", ""), Comes::News);
        }
    }

    /// The library was read again: the editor, if it is open, says what is locked now.
    pub(super) fn unlocks_again(&self) {
        if self.unlocks_check() && self.on_avatar_form() {
            self.show_form();
        }
    }

    /// what the profile page counts: hidden games are left out
    fn unlock_facts(&self) -> Facts {
        let l = self.rows.borrow();
        let shown = || l.iter().filter(|r| !r.hidden);
        let t = data::local(data::now());
        Facts {
            played: (!l.is_empty()).then(|| Played {
                total: shown().map(|r| r.seconds).sum(),
                longest: shown().map(|r| r.seconds).max().unwrap_or(0),
                favourites: shown().filter(|r| r.favourite).count(),
            }),
            today: (t.1, t.2),
        }
    }

    /// The most played game and the two colours of its cover; without a cover those of the colour its tile is drawn
    /// in. Nothing played yet: nobody's fan, the tee stays as it was made.
    fn fan_look(&self) {
        let l = self.rows.borrow();
        if l.is_empty() {
            return;
        }
        let most = l
            .iter()
            .filter(|r| !r.hidden && r.seconds > 0)
            .max_by_key(|r| (r.seconds, std::cmp::Reverse(r.id)));
        *self.unlocks.fan.borrow_mut() = most.map(|r| {
            let seen = {
                let art = self.art.borrow();
                art.get(&r.id)
                    .and_then(|(cover, tile, made)| {
                        cover.as_ref().or((!made).then_some(tile))?.to_rgba8()
                    })
                    .and_then(|p| {
                        cover_colours(p.as_bytes(), p.width() as usize, p.height() as usize)
                    })
            };
            let c = seen.unwrap_or_else(|| {
                let a = lco_api::media::accent_of(&r.key);
                from_one([a.red(), a.green(), a.blue()])
            });
            Fan {
                id: r.id,
                name: r.name.clone(),
                colours: c.map(hex),
            }
        });
    }

    /// The cover of a game came: is it the one the fan tee is about?
    pub(super) fn unlocks_cover(&self, id: i64) {
        if self
            .unlocks
            .fan
            .borrow()
            .as_ref()
            .is_some_and(|f| f.id == id)
        {
            self.fan_look();
            self.unlocks_tell();
        }
    }

    /// tells the figures' host, once there is one
    fn unlocks_tell(&self) {
        let Some(v) = self.avatar.get() else {
            return;
        };
        let shut = (self.unlocks.locks.borrow().iter())
            .map(|l| (l.row.clone(), l.choice.clone()))
            .collect();
        let fan = (self.unlocks.fan.borrow().as_ref()).map(|f| f.colours.clone());
        v.with(|x, now| {
            x.with_cast(now, |c| {
                c.lock(shut);
                c.fan(fan);
            })
        });
    }

    /// Why this choice of the editor cannot be made now, as (sign, words); `None` when it can. What is worn already
    /// can be kept and gone back to, so it is never held.
    pub(super) fn unlocks_held(
        &self,
        c: &Cast,
        row: &str,
        choice: &str,
    ) -> Option<(&'static str, String)> {
        if c.shut(row, choice) {
            let l = self.unlocks.locks.borrow();
            let words = (l.iter().find(|l| l.row == row && l.choice == choice))
                .map(|l| l.words.clone())
                .unwrap_or_default();
            return Some(("lock", words));
        }
        // a colour of the fan tee would change nothing
        (self.unlocks_tee_colours(row))
            .then(|| self.unlocks_fan(c))?
            .map(|words| ("", words))
    }

    /// The fan tee is worn, and the colours of the user's game are on it: the words for it. `None` with every other top,
    /// and while no game was played: then the colours are the user's own.
    pub(super) fn unlocks_fan(&self, c: &Cast) -> Option<String> {
        let tee = self.unlocks.tee.get();
        let fan = self.unlocks.fan.borrow();
        let f = fan.as_ref()?;
        (c.look().0.get(tee.0).is_some_and(|t| t == tee.1))
            .then(|| format!("The fan T-shirt is in the colours of {}.", f.name))
    }

    /// Is this the row the fan tee is in?
    pub(super) fn unlocks_is_top(&self, row: &str) -> bool {
        self.unlocks.tee.get().0 == row
    }

    /// Is this the row whose choice the colours of the user's game replace on the fan tee?
    pub(super) fn unlocks_tee_colours(&self, row: &str) -> bool {
        let rows = &lco_avatar::builtin::rows().rows;
        (rows.iter()).any(|r| r.id == row && r.slot == self.unlocks.tee.get().0)
    }

    /// Does the editor refuse this choice now? One that has to be earned, one of a row that has nothing to do, and every
    /// one of a row that something else hides whole (the row is closed). What does not come through the form's rows
    /// (Random, Start again, a figure that is taken) is not asked here.
    pub(super) fn avatar_refuses(&self, c: &Cast, row: &str, choice: &str) -> bool {
        let form = c.form();
        let look = |id: &str| -> &str {
            (form.iter().find(|r| r.id == id))
                .and_then(|r| r.chosen.map(|i| r.choices[i].id.as_str()))
                .unwrap_or("")
        };
        covered_whole(&look, row).is_some() || self.unlocks_held(c, row, choice).is_some()
    }

    /// Is this a choice of the editor that is refused now? Then the sound of a refused press says so; the reason
    /// stands on the page (`Choice.detail`, `FormRow.help`).
    pub(super) fn avatar_refused(&self, row: &str, i: usize) -> bool {
        let no = self.on_avatar_form()
            && self.avatar.get().is_some_and(|v| {
                v.with(|x, now| {
                    x.with_cast(now, |c| {
                        c.form()
                            .iter()
                            .find(|r| r.id == row)
                            .and_then(|r| r.choices.get(i))
                            .is_some_and(|e| self.avatar_refuses(c, row, &e.id))
                    })
                })
            });
        if no {
            self.sound("error");
        }
        no
    }
}

#[cfg(test)]
#[path = "unlocks_tests.rs"]
pub(super) mod tests;
