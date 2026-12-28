//! A scripted player for the tests of the hosts: [`scripted`] gives a [`Starter`] that starts nothing and a
//! [`Script`] that says what the player does and tells what was asked of it.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::{Playing, Starter};
use crate::preview::{Event, Frames, SLOTS, State};

#[derive(Default)]
struct Inner {
    started: Vec<(PathBuf, (u32, u32), bool)>,
    queue: VecDeque<Event>,
    paint: Vec<(usize, [u8; 4])>,
    commands: Vec<String>,
    refuse: Option<String>,
    alive: usize,
}

/// The other end of the scripted player.
#[derive(Clone, Default)]
pub struct Script(Arc<Mutex<Inner>>);

impl Script {
    fn get(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The next poll reports this.
    pub fn push(&self, e: Event) {
        self.get().queue.push_back(e);
    }

    /// The next poll reports a new picture of one colour (RGBA) in this slot.
    pub fn picture(&self, slot: usize, rgba: [u8; 4]) {
        let mut i = self.get();
        i.paint.push((slot, rgba));
        i.queue.push_back(Event::Frame(slot));
    }

    /// The next start fails with these words.
    pub fn refuse(&self, why: &str) {
        self.get().refuse = Some(why.to_string());
    }

    /// The clips that were started: the file, the size, with sound.
    pub fn started(&self) -> Vec<(PathBuf, (u32, u32), bool)> {
        self.get().started.clone()
    }

    /// What was asked of the players, in order: `pause`, `resume`, `seek <secs>`, `trim on|off`, `step
    /// <by>`, `play <from> <to>`, `quit`.
    pub fn commands(&self) -> Vec<String> {
        self.get().commands.clone()
    }

    /// Forgets what was asked so far.
    pub fn forget(&self) {
        self.get().commands.clear();
    }

    /// Players that were started and not ended yet.
    pub fn alive(&self) -> usize {
        self.get().alive
    }
}

struct Scripted {
    script: Script,
    size: (u32, u32),
    state: State,
    slots: Vec<Vec<u8>>,
    ended: bool,
}

impl Frames for Scripted {
    fn poll(&mut self) -> Vec<Event> {
        let (events, paint) = {
            let mut i = self.script.get();
            (
                i.queue.drain(..).collect::<Vec<_>>(),
                std::mem::take(&mut i.paint),
            )
        };
        for (slot, rgba) in paint {
            for p in self.slots[slot].as_chunks_mut::<4>().0 {
                *p = rgba;
            }
        }
        for e in &events {
            match e {
                Event::Frame(_) if self.state == State::Poster => self.state = State::Playing,
                Event::State(s) => self.state = *s,
                Event::Ended => self.state = State::Ended,
                Event::Failed(_) => self.state = State::Failed,
                _ => {}
            }
        }
        events
    }

    fn frame(&self, slot: usize) -> &[u8] {
        self.slots.get(slot).map_or(&[], |s| s)
    }

    fn pause(&mut self) {
        self.script.get().commands.push("pause".into());
        self.state = State::Paused;
    }

    fn resume(&mut self) {
        self.script.get().commands.push("resume".into());
        self.state = State::Playing;
    }

    fn seek(&mut self, secs: f64) {
        self.script.get().commands.push(format!("seek {secs:.2}"));
    }

    fn trim(&mut self, on: bool) {
        let on_off = if on { "on" } else { "off" };
        self.script.get().commands.push(format!("trim {on_off}"));
        if on {
            self.state = State::Paused;
        }
    }

    fn step(&mut self, by: i32) {
        self.script.get().commands.push(format!("step {by}"));
    }

    fn play_part(&mut self, from: f64, to: f64) {
        self.script
            .get()
            .commands
            .push(format!("play {from:.2} {to:.2}"));
        self.state = State::Playing;
    }

    fn stop(&mut self) {
        if !std::mem::replace(&mut self.ended, true) {
            let mut i = self.script.get();
            i.commands.push("quit".into());
            i.alive -= 1;
        }
    }

    fn size(&self) -> (u32, u32) {
        self.size
    }

    fn state(&self) -> State {
        self.state
    }
}

impl Drop for Scripted {
    fn drop(&mut self) {
        self.stop();
    }
}

/// A starter that starts nothing, and the script of its players.
pub fn scripted() -> (Starter, Script) {
    let script = Script::default();
    let s = script.clone();
    let start: Starter = Arc::new(move |path: &Path, size, sound| {
        let mut i = s.get();
        if let Some(why) = i.refuse.take() {
            return Err(why);
        }
        i.started.push((path.to_path_buf(), size, sound));
        i.alive += 1;
        drop(i);
        let n = size.0 as usize * size.1 as usize * 4;
        Ok(Box::new(Scripted {
            script: s.clone(),
            size,
            state: State::Poster,
            slots: vec![vec![0; n]; SLOTS],
            ended: false,
        }) as Playing)
    });
    (start, script)
}
