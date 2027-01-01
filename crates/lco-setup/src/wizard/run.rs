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
    /// "Install all missing" goes on on this page.
    all: Option<PageId>,
    /// What the first command of it that did not work said. The others go on, and this is shown at the end.
    trouble: Option<(String, String)>,
    tried: BTreeSet<String>,
    stop_after: bool,
    /// Something was run since the window opened.
    pub ran: bool,
    pub password: bool,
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

    /// Our packages are copied out of the image right before their command can be run.
    fn lay_out(&self, cmd: &Cmd) -> Result<(), String> {
        let (Cmd::Ours(files), Some(facts)) = (cmd, &self.facts) else {
            return Ok(());
        };
        let cache = self.host.home().join(".cache/foyer-setup");
        for file in files {
            let package = facts
                .bundle
                .values()
                .find(|p| &p.file == file)
                .ok_or("That package is not in this version.")?;
            let to = cache.join(file);
            self.host
                .copy(&package.path, &to)
                .map_err(|e| format!("Could not copy the package: {e}"))?;
            if self.host.size(&to) != self.host.size(&package.path) {
                return Err("The copy of the package is not whole. Check the free space.".into());
            }
        }
        Ok(())
    }

    /// Keeps a copy of the Lutris library before our Lutris replaces the one there.
    fn back_up(&self, rows: &[&str]) -> Result<(), String> {
        if !rows.contains(&"lutris.ours") {
            return Ok(());
        }
        let data = crate::settings::Paths::of(self.host.as_ref()).data;
        let library = data.join("lutris/pga.db");
        let to = data.join("lutris-console/backups/pga.db.before-setup");
        // the first copy is the one from before the wizard: never written over
        if !self.host.exists(&library) || self.host.exists(&to) {
            return Ok(());
        }
        let failed = |e: std::io::Error| format!("Could not save a copy of your library: {e}");
        self.host.copy(&library, &to).map_err(failed)?;
        let wal = data.join("lutris/pga.db-wal");
        if self.host.exists(&wal) {
            let to = data.join("lutris-console/backups/pga.db.before-setup-wal");
            self.host.copy(&wal, &to).map_err(failed)?;
        }
        Ok(())
    }

    /// Restarting Steam or the controller service under a game would take the game with it.
    fn under_a_game(&self, job: &Job) -> bool {
        (pages::extensions::restarts_steam(&job.cmd)
            || job.rows.iter().any(|r| r.0 == pages::IP_ROW))
            // looked at now: the last facts may be minutes old
            && crate::facts::game_running(&crate::facts::processes(self.host.as_ref()))
    }

    fn start(&mut self, job: Job) -> Vec<Effect> {
        if job.cmd.packaged()
            && self
                .facts
                .as_ref()
                .is_some_and(|f| f.system.lock == Lock::Busy)
        {
            self.run.all = None;
            return vec![
                Effect::Toast(
                    "Another package tool is open. Close it, then press Run again.".into(),
                ),
                Effect::Look,
            ];
        }
        let rows: Vec<&str> = job.rows.iter().map(|r| r.0).collect();
        if self.under_a_game(&job) {
            self.run.all = None;
            return vec![
                Effect::Toast("A game is running. Close it, then press Run again.".into()),
                Effect::Look,
            ];
        }
        if let Err(why) = self.back_up(&rows).and_then(|()| self.lay_out(&job.cmd)) {
            self.run.all = None;
            return vec![Effect::Toast(why)];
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
        self.run.stop_after = false;
        self.run.ran = true;
        self.run.job = Some(job);
        // it will ask for a password, or has questions: the terminal is where to answer
        if shell::uses_sudo(&line) {
            vec![Effect::Feed(line), Effect::FocusTerminal]
        } else {
            vec![Effect::Feed(line)]
        }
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
        if !step.runnable() || self.notes.skips(self.page) {
            return Vec::new();
        }
        let Some(cmd) = step.cmd.clone() else {
            return Vec::new();
        };
        self.run.all = None;
        self.run.tried.clear();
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
        if self.notes.skips(id) {
            return None;
        }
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
        self.run.tried.clear();
        self.start(job)
    }

    pub(super) fn stop(&mut self) -> Vec<Effect> {
        self.run.all = None;
        match &self.run.job {
            Some(job) if job.cmd.stoppable() && self.run.code.is_none() => vec![Effect::Interrupt],
            Some(_) => {
                self.run.stop_after = true;
                vec![Effect::Toast(
                    "A package is being installed and must not be cut off. It stops after this step.".into(),
                )]
            }
            None => Vec::new(),
        }
    }

    pub(super) fn copy_command(&mut self, id: &str) -> Vec<Effect> {
        let Some(cmd) = self
            .built(self.page)
            .and_then(|p| self.find(&p, id))
            .and_then(|s| s.cmd)
        else {
            return Vec::new();
        };
        // run by hand, it needs the package in place and the library copied just the same
        if let Err(why) = self.back_up(&[id]).and_then(|()| self.lay_out(&cmd)) {
            return vec![Effect::Toast(why)];
        }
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
                in_wheel: false,
                nano: true,
            };
            let who = self.facts.as_ref().map_or(nobody, |f| f.rights());
            self.run.why = shell::diagnose(code, text, &job.cmd.line(), job.page, who);
            if matches!(self.run.why, Some((shell::REFUSED, _))) {
                self.sudo_refused = true;
            } else if code == 0 && job.cmd.line().contains("sudo") {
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
        let said = if said.is_empty() {
            "Foyer printed nothing."
        } else {
            said
        };
        vec![Effect::Say(said.to_owned()), Effect::FocusTerminal]
    }

    /// The program in the terminal waits for a password (the terminal's echo is off) or no longer does.
    pub fn asking(&mut self, password: bool) {
        self.run.password = password;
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
            if ready || further {
                if let Cmd::Ours(files) = &job.cmd {
                    let bundle = self.facts.as_ref().map(|f| &f.bundle);
                    let names = bundle.into_iter().flatten();
                    self.notes.installed.extend(
                        names
                            .filter(|(_, p)| files.contains(&p.file))
                            .map(|(n, _)| n.clone()),
                    );
                }
                if [
                    "pads.xpadneo",
                    "pads.xone",
                    "pc.nvidia",
                    "pc.amd",
                    "pc.intel",
                ]
                .contains(id)
                    && let Some(f) = &self.facts
                {
                    self.notes.restart_boot = f.system.boot_id.clone();
                }
            } else {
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
            None => self.outcome(code, failed, &job),
        });
        // what the page can do without does not hold up the rest of it
        let all = self.run.all == Some(job.page) && !self.run.stop_after && code != 130;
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
            if let Some(first) = self.run.trouble.take() {
                self.run.result = Some(first);
            }
        }
        self.run.all = None;
        Vec::new()
    }

    fn outcome(&self, code: i32, failed: bool, job: &Job) -> (String, String) {
        let updates = self
            .facts
            .as_ref()
            .is_some_and(|f| matches!(f.system.updates, crate::facts::Updates::Waiting(_)));
        if !failed {
            return (
                "Finished".into(),
                "The command ran. The row on the left now shows where it stands.".into(),
            );
        }
        let (head, text) = match code {
            130 => ("Stopped".to_owned(), "Press Run to start again."),
            0 => (
                "It ran, and the test still fails".to_owned(),
                "Read the last lines above, fix what they say, then press Run again.",
            ),
            n if updates && job.cmd.packaged() && job.page != PageId::YourPc => (
                format!("It did not finish (code {n})"),
                "Install System updates on page 1 first, then press Run again.",
            ),
            n => (
                format!("It did not finish (code {n})"),
                "Read the last lines above, fix what they say, then press Run again.",
            ),
        };
        (head, text.into())
    }

    /// The window is about to close: `Some` = the question to ask first (something is being installed).
    pub fn closing(&self) -> Option<String> {
        let job = self.run.job.as_ref().filter(|_| self.run.code.is_none())?;
        Some(
            if job.cmd.packaged() || pages::extensions::restarts_steam(&job.cmd) {
                "Something is still being installed. Closing now can leave it half done.".into()
            } else {
                "A command is still running. Closing now stops it.".into()
            },
        )
    }
}
