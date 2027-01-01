//! Running commands: one at a time, judged by looking at the PC again, not by the exit code alone.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use super::Wizard;
use crate::facts::Lock;
use crate::model::*;
use crate::pages::{self, Cmd, Page, Step};
use crate::shell;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone)]
pub(super) struct Job {
    pub page: PageId,
    pub cmd: Cmd,
    /// The rows it is for, each with its own command as it was.
    pub rows: Vec<(&'static str, String)>,
}

#[derive(Debug, Default)]
pub(super) struct Run {
    pub job: Option<Job>,
    /// The command ended with this code; the PC is being looked at.
    pub code: Option<i32>,
    /// The page's button goes on on this page.
    all: Option<PageId>,
    /// What the first command of it that did not work said. The others go on, and this is shown at the end.
    trouble: Option<(String, String)>,
    tried: BTreeSet<String>,
    pub password: bool,
    /// The password was typed since the page's button was pressed.
    given: bool,
    /// There is something to see or to do in the terminal: it is shown without being asked for.
    pub eye: bool,
    /// Rows whose last try did not work: the word they show.
    pub failed: BTreeMap<&'static str, String>,
    /// Head and text under the terminal about the last command.
    pub result: Option<(String, String)>,
    /// What the terminal's own lines said went wrong with the command that ended.
    why: Option<(&'static str, String)>,
    /// The result says what to do: it stays over a change of page, until the next command.
    pub sticky: bool,
}

impl Run {
    pub fn on(&self, page: PageId) -> bool {
        self.job.as_ref().is_some_and(|j| j.page == page)
    }
    pub fn has(&self, id: &str) -> bool {
        self.job
            .as_ref()
            .is_some_and(|j| j.rows.iter().any(|r| r.0 == id))
    }
    pub fn forget_result(&mut self) {
        if self.job.is_none() && !self.sticky {
            self.result = None;
            self.eye = false;
        }
    }
}

fn own_line(step: &Step) -> String {
    step.cmd.as_ref().map(Cmd::line).unwrap_or_default()
}

impl Wizard {
    fn find(&self, page: &Page, id: &str) -> Option<Step> {
        page.steps().into_iter().find(|s| s.id == id).cloned()
    }

    /// Restarting Steam or the controller service under a game would take the game with it.
    fn under_a_game(&self, job: &Job) -> bool {
        job.cmd.stops_a_game()
            // looked at now: the last facts may be minutes old
            && crate::facts::game_running(&crate::facts::processes(self.host.as_ref()))
    }

    /// The page's button is done with what it had to do, or cannot go on.
    fn batch_over(&mut self) -> Vec<Effect> {
        let held = self.run.all.take().is_some() && std::mem::take(&mut self.run.given);
        held.then_some(Effect::Hold(false)).into_iter().collect()
    }

    pub(super) fn start(&mut self, job: Job) -> Vec<Effect> {
        let lock = self.facts.as_ref().map(|f| f.system.lock);
        let held_up = if job.cmd.packaged() && lock == Some(Lock::Busy) {
            Some("Another package tool is open. Close it, then try again.")
        } else if self.under_a_game(&job) {
            Some("A game is running. Close it, then try again.")
        } else {
            None
        };
        if let Some(why) = held_up {
            let mut out = self.batch_over();
            out.extend([Effect::Toast(why.into()), Effect::Look]);
            return out;
        }
        let line = job.cmd.line();
        for (id, _) in &job.rows {
            self.run.failed.remove(id);
        }
        self.run.tried.insert(line.clone());
        self.run.result = None;
        self.run.why = None;
        self.run.sticky = false;
        self.run.code = None;
        // it has questions: the terminal is where to answer. (Once it came for the password it stays until the button is done.)
        self.run.eye = job.cmd.asks() || self.run.given;
        let (root, asks) = (job.cmd.as_root(), job.cmd.asks());
        self.run.job = Some(job);
        let mut out = Vec::new();
        // (a system that asks for none has nothing to keep)
        if root && self.run.all.is_some() && self.run.given {
            out.push(Effect::Hold(true));
        }
        out.push(Effect::Feed(line));
        if root || asks {
            out.push(Effect::FocusTerminal);
        }
        out
    }

    pub(super) fn run_row(&mut self, id: &str) -> Vec<Effect> {
        if self.run.job.is_some() {
            return vec![Effect::Toast(
                "One command at a time. Wait for this one to end.".into(),
            )];
        }
        let Some(step) = self.built(self.page).and_then(|p| self.find(&p, id)) else {
            return Vec::new();
        };
        if !step.runnable() {
            return Vec::new();
        }
        let Some(cmd) = step.cmd.clone() else {
            return Vec::new();
        };
        self.run.tried.clear();
        self.run.given = false;
        self.start(Job {
            page: self.page,
            rows: vec![(step.id, own_line(&step))],
            cmd,
        })
    }

    /// The rows that did not work a moment ago and that the page can do without: the button leaves them out.
    pub(super) fn given_up(&self, page: &Page) -> BTreeSet<&'static str> {
        let steps = page.steps().into_iter();
        steps
            .filter(|s| !s.required && self.run.failed.contains_key(s.id))
            .map(|s| s.id)
            .collect()
    }

    fn next_job(&self, id: PageId) -> Option<Job> {
        let page = self.built(id)?;
        let (cmd, ids) = pages::batch(&page, &self.given_up(&page))?;
        let rows = ids
            .iter()
            .filter_map(|id| self.find(&page, id))
            .map(|s| (s.id, own_line(&s)))
            .collect();
        Some(Job {
            page: id,
            cmd,
            rows,
        })
    }

    pub(super) fn run_all(&mut self) -> Vec<Effect> {
        if self.run.job.is_some() {
            return Vec::new();
        }
        let Some(job) = self.next_job(self.page) else {
            return Vec::new();
        };
        self.run.trouble = None;
        self.run.all = Some(self.page);
        self.run.given = false;
        self.run.tried.clear();
        self.start(job)
    }

    /// "Open Foyer" with the switch on that keeps the file: it is copied first, and Foyer opens from there. Once it did not work,
    /// the next press goes on without.
    pub(super) fn keep_first(&self) -> Option<Job> {
        const ROW: &str = "end.keep";
        let facts = self.facts.as_ref()?;
        // (the switch stands on the last page: whoever leaves before that was not asked)
        let asked = self.page == PageId::Finish && !self.run.failed.contains_key(ROW);
        if !asked || !pages::keeps(&self.ctx(facts)) {
            return None;
        }
        let cmd = pages::keep_command(facts.appimage.as_deref()?)?;
        Some(Job {
            page: PageId::Finish,
            rows: vec![(ROW, cmd.line())],
            cmd,
        })
    }

    pub(super) fn copy_command(&mut self, id: &str) -> Vec<Effect> {
        let Some(cmd) = self
            .built(self.page)
            .and_then(|p| self.find(&p, id))
            .and_then(|s| s.cmd)
        else {
            return Vec::new();
        };
        vec![Effect::Copy(cmd.line())]
    }

    /// The line that was fed last is done: its exit code (130 after Ctrl+C). Also called when the user ran something of
    /// their own in the terminal, with nothing of the wizard's under way.
    pub fn ended(&mut self, code: i32) -> Vec<Effect> {
        self.run.password = false;
        if self.run.job.is_some() && self.run.code.is_none() {
            self.run.code = Some(code);
        } else if self.run.job.is_none() && self.run.sticky {
            // the user ran something of their own: the old words no longer are about the last command
            self.run.sticky = false;
            self.run.result = None;
        }
        vec![Effect::Look]
    }

    /// The terminal's text, given after [`Wizard::ended`] and before the look: a command that failed says why there.
    pub fn printed(&mut self, text: &str) {
        if let (Some(job), Some(code)) = (&self.run.job, self.run.code) {
            let nobody = shell::Rights {
                user: "$USER",
                tool: crate::facts::Tool::Unknown,
                in_group: false,
                nano: true,
            };
            let who = self.facts.as_ref().map_or(nobody, |f| f.rights());
            self.run.why = shell::diagnose(code, text, &job.cmd.line(), who);
            if matches!(self.run.why, Some((shell::REFUSED, _))) {
                self.sudo_refused = true;
            } else if code == 0 && job.cmd.as_root() {
                self.sudo_refused = false;
            }
        }
    }

    /// Is a command's end waiting for the look that judges it?
    pub fn judging(&self) -> bool {
        self.run.job.is_some() && self.run.code.is_some()
    }

    /// Foyer was started and ended again at once: `said` is the last of what it printed.
    pub fn foyer_ended(&mut self, said: &str) -> Vec<Effect> {
        self.run.result = Some((
            "Foyer closed again at once".into(),
            "Its last lines are above. Press Open Foyer to try again.".into(),
        ));
        self.run.sticky = true;
        self.run.eye = true;
        let said = if said.is_empty() {
            "Foyer printed nothing."
        } else {
            said
        };
        vec![Effect::Say(said.to_owned()), Effect::FocusTerminal]
    }

    /// The program in the terminal waits for a password (the terminal's echo is off) or no longer does.
    pub fn asking(&mut self, password: bool) -> Vec<Effect> {
        let given = self.run.password && !password;
        self.run.password = password;
        self.run.eye |= password;
        self.run.given |= given;
        match given && self.run.all.is_some() {
            true => vec![Effect::Hold(true)],
            false => Vec::new(),
        }
    }

    /// New facts are here: judge the command that ended, and go on with the next when all went well.
    pub(super) fn looked(&mut self) -> Vec<Effect> {
        let Some(code) = self.run.code else {
            return Vec::new();
        };
        let Some(job) = self.run.job.take() else {
            return Vec::new();
        };
        self.run.code = None;
        let updated = code == 0 && job.rows.iter().any(|r| r.0 == "pc.updates");
        if updated {
            self.notes.updated_at = self.host.now();
        }
        let page = self.built(job.page);
        let mut failed = false;
        let mut needed = false;
        for (id, line) in &job.rows {
            let step = page.as_ref().and_then(|p| self.find(p, id));
            // some rows leave the page once their work is done
            let ready = step.as_ref().map_or(code == 0, |s| s.ready);
            // a row that now asks for its next command has come one step further
            let further = code == 0 && step.as_ref().is_some_and(|s| own_line(s) != *line);
            if !ready && !further {
                failed = true;
                needed |= step.as_ref().is_some_and(|s| s.required);
                let word = match code {
                    0 => "Not ready",
                    130 => "Stopped",
                    _ => "Did not work",
                };
                self.run.failed.insert(id, word.into());
            }
        }
        let _ = self.notes.save(self.host.as_ref());
        let why = self.run.why.take().filter(|_| failed);
        self.run.sticky = why.is_some();
        self.run.result = Some(match why {
            Some((head, text)) => (head.into(), text),
            None => self.outcome(code, failed),
        });
        // what the page can do without does not hold up the rest of it
        let all = self.run.all == Some(job.page) && code != 130;
        if all && !needed && (failed || code == 0) {
            if failed && self.run.trouble.is_none() {
                self.run.trouble = self.run.result.clone();
            }
            if let Some(next) = self.next_job(job.page)
                // never the same line twice in one go
                && !self.run.tried.contains(&next.cmd.line())
            {
                return self.start(next);
            }
        }
        let mut out = self.batch_over();
        let trouble = self.run.trouble.take();
        let well = !failed && trouble.is_none();
        if let Some(first) = trouble {
            self.run.result = Some(first);
        }
        // what went well needs no look at the terminal
        self.run.eye = !well;
        if !well {
            return out;
        }
        match job.page {
            _ if self.page != job.page => {}
            // "Add and continue"
            PageId::Extras if all && !self.still_to_do(job.page) => out.extend(self.next()),
            PageId::Finish => out.extend(self.open_foyer()),
            _ => {}
        }
        out
    }

    /// Something on the page is the user's to do first, and the rest waits for it.
    fn still_to_do(&self, page: PageId) -> bool {
        let page = self.built(page);
        let open = |s: &&Step| !s.ready && s.unavailable.is_none();
        page.is_some_and(|p| p.steps().iter().any(open))
    }

    fn outcome(&self, code: i32, failed: bool) -> (String, String) {
        if !failed {
            return (
                "Finished".into(),
                "The command ran. The page shows where it stands.".into(),
            );
        }
        let (head, text) = match code {
            130 => ("Stopped".to_owned(), "Press Try again to start it again."),
            0 => (
                "It ran, but something is still missing".to_owned(),
                "Read the last lines above, fix what they say, then press Try again.",
            ),
            n => (
                format!("It did not finish (code {n})"),
                "Read the last lines above, fix what they say, then press Try again.",
            ),
        };
        (head, text.into())
    }

    /// The window is about to close: `Some` = the question to ask first (something is being installed).
    pub fn closing(&self) -> Option<String> {
        let job = self.run.job.as_ref().filter(|_| self.run.code.is_none())?;
        Some(if job.cmd.as_root() || job.cmd.restarts_steam() {
            "Something is still being installed. Closing now can leave it half done.".into()
        } else {
            "A command is still running. Closing now stops it.".into()
        })
    }
}
