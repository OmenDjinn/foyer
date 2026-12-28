//! The transitions of a change in progress, as a small pure state machine (no pad, no bus, no
//! clock of its own: the caller passes `now`), so they are tested without a device.
//!
//! A change waits for the buttons to be let go (at most [`HELD_CAP`]), closes the pads and sends the
//! job, waits for the answer (at most [`ANSWER_WITHIN`]; a failed send or a dead worker is the same
//! as no answer), then scans for the pads every [`RESCAN_EVERY`] until [`RESCAN_LIMIT`]. The same
//! scan serves pads that vanished while the menu was open ([`Change::rescan`]).

use crate::Answer;
use crate::menu::Job;
use lco_core::pad_combo::EXIT_TO_CONSOLE;
use lco_desktop::inputplumber::State;
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

pub const NOT_ANSWERING: &str = "InputPlumber is not answering";
/// How long the job may wait for the buttons to be let go before it goes out anyway.
pub const HELD_CAP: Duration = Duration::from_secs(2);
/// How long the worker has to answer.
pub const ANSWER_WITHIN: Duration = Duration::from_secs(10);
pub const RESCAN_EVERY: Duration = Duration::from_millis(150);
pub const RESCAN_LIMIT: Duration = Duration::from_secs(3);
/// One of several pads vanished: look once more after this, so the recreated node is found.
pub const VANISH_DELAY: Duration = Duration::from_millis(300);

/// How often the guide looks at /dev/input for a pad that came or went.
pub const NODES_EVERY: Duration = Duration::from_secs(1);

/// The `event*` nodes of /dev/input now.
pub fn event_nodes() -> BTreeSet<String> {
    std::fs::read_dir("/dev/input")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.starts_with("event"))
        .collect()
}

/// Remembers the set of input nodes and says when it changed (a pad plugged in or gone).
#[derive(Default)]
pub struct NodeWatch {
    last: Option<BTreeSet<String>>,
}

impl NodeWatch {
    /// The first set only becomes the baseline; later ones say whether they differ from the one before.
    pub fn changed(&mut self, now: BTreeSet<String>) -> bool {
        let same = self.last.as_ref().is_none_or(|l| *l == now);
        self.last = Some(now);
        !same
    }

    /// Forget the baseline (the menu was busy: nodes made meanwhile are not news).
    pub fn reset(&mut self) {
        self.last = None;
    }
}

/// What the caller does next.
#[derive(Debug, PartialEq)]
pub enum Step {
    /// Nothing yet.
    Wait,
    /// Close the pads and send this job (then [`Change::send_failed`] if the send did not go).
    Send(Job),
    /// Scan for the pads and report how many with [`Change::found`].
    Rescan,
    /// Back to the menu, with the answer to show (none after a rescan only).
    Done(Option<Answer>),
    /// No pad came back: close the overlay with code 0.
    Close,
}

enum Stage {
    Release {
        since: Instant,
        job: Job,
    },
    Sent {
        at: Instant,
    },
    Scan {
        next: Instant,
        until: Instant,
        expect: usize,
        answer: Option<Answer>,
    },
}

pub struct Change {
    stage: Stage,
    /// the job's answer says how many pads are on (it is a state of a changed order or switch)
    counts: bool,
}

impl Change {
    pub fn new(job: Job, now: Instant) -> Change {
        let counts = matches!(job, Job::Order(_) | Job::On(..));
        Change {
            stage: Stage::Release { since: now, job },
            counts,
        }
    }

    /// Look for the pads again with no job: the first scan after `first`, giving up after `limit`.
    pub fn rescan(now: Instant, first: Duration, limit: Duration) -> Change {
        Change {
            stage: Stage::Scan {
                next: now + first,
                until: now + limit,
                expect: 0,
                answer: None,
            },
            counts: false,
        }
    }

    /// True while the job waits for its answer.
    pub fn awaiting(&self) -> bool {
        matches!(self.stage, Stage::Sent { .. })
    }

    /// When the next scan is due, if one is waiting.
    pub fn next_scan(&self) -> Option<Instant> {
        match self.stage {
            Stage::Scan { next, .. } => Some(next),
            _ => None,
        }
    }

    /// The combo held: it leaves for the console from every stage.
    pub fn on_hold(&self) -> i32 {
        EXIT_TO_CONSOLE
    }

    fn answered(&mut self, now: Instant, a: Answer) {
        let expect = match &a {
            Ok(State {
                managing: true,
                pads,
            }) if self.counts => pads.iter().filter(|p| p.on).count(),
            _ => 0,
        };
        self.stage = Stage::Scan {
            next: now,
            until: now + RESCAN_LIMIT,
            expect,
            answer: Some(a),
        };
    }

    /// The send did not go, or the worker is gone: the answer is an error.
    pub fn send_failed(&mut self, now: Instant) {
        if self.awaiting() {
            self.answered(now, Err(NOT_ANSWERING.into()));
        }
    }

    /// One look at the clock. `held`: a button is held; `answer`: what the worker said, if it did.
    pub fn step(&mut self, now: Instant, held: bool, answer: Option<Answer>) -> Step {
        match &self.stage {
            Stage::Release { since, job } => {
                if !held || now.saturating_duration_since(*since) >= HELD_CAP {
                    let job = job.clone();
                    self.stage = Stage::Sent { at: now };
                    Step::Send(job)
                } else {
                    Step::Wait
                }
            }
            Stage::Sent { at } => {
                let late = now.saturating_duration_since(*at) >= ANSWER_WITHIN;
                match answer {
                    Some(a) => self.answered(now, a),
                    None if late => self.answered(now, Err(NOT_ANSWERING.into())),
                    None => return Step::Wait,
                }
                self.step(now, held, None)
            }
            Stage::Scan { next, .. } => {
                if now >= *next {
                    Step::Rescan
                } else {
                    Step::Wait
                }
            }
        }
    }

    /// The scan found `n` pads.
    pub fn found(&mut self, now: Instant, n: usize) -> Step {
        let Stage::Scan {
            next,
            until,
            expect,
            answer,
        } = &mut self.stage
        else {
            return Step::Wait;
        };
        if n > 0 && n >= *expect {
            Step::Done(answer.take())
        } else if now >= *until {
            // out of time: take whatever is there
            if n > 0 {
                Step::Done(answer.take())
            } else {
                Step::Close
            }
        } else {
            *next = now + RESCAN_EVERY;
            Step::Wait
        }
    }
}

#[cfg(test)]
#[path = "reopen_tests.rs"]
mod tests;
