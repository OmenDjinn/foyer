//! One thread for everything that takes long: the folder, reading a file, stills, look.toml, and
//! what the card's half hands it. A job that panics ends as an answer; one that takes more than 20
//! s is given up: its thread is told to stop and left alone, another one goes on with the rest. The
//! caller's thread only puts jobs down and takes answers away.
use crate::builtin;
use crate::cast::{FileSays, OwnFile};
use crate::choices::Saved;
use crate::folder::Folder;
use crate::host::{Job, StillId};
use crate::limits;
use crate::loaded::{FileKey, Loaded, Shelf};
use crate::refused::{Refused, Stop};
use crate::still::{self, Still, Want};
use std::any::Any;
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

/// bytes of models that are kept between two jobs (one is always kept)
pub const SHELF: usize = 192 << 20;
/// Threads that may be left alone. After that no file of the user is read any more until the
/// program is started again.
pub const GIVEN_UP: u32 = 3;
/// jobs that may wait
pub const QUEUE: usize = 256;
/// enough for the JSON reader at its deepest
const STACK: usize = 8 << 20;

/// Called when there is an answer: on the worker's thread, but on the caller's when a job is refused
/// or given up. So it may do nothing but post an event to the window's thread; a call back into the
/// bridge from inside it would come while the bridge is at work.
pub type Wake = Arc<dyn Fn() + Send + Sync>;
/// what a piece of work gives back
pub type Made = Box<dyn Any + Send>;
/// Work that belongs to somebody else (the card's half).
pub type Work = Box<dyn FnOnce(&mut Tools) -> Result<Made, Refused> + Send>;

pub enum Task {
    Job(Job),
    /// key, does it read a file of the user, what to do
    Work(u64, bool, Work),
}

#[derive(Debug)]
pub enum Answer {
    Folder {
        files: Vec<OwnFile>,
        /// look.toml, taken apart
        look: Option<Saved>,
    },
    Still {
        id: StillId,
        result: Result<Still, Refused>,
    },
    Checked {
        id: String,
        result: Result<FileSays, Refused>,
    },
    Saved(bool),
    Work {
        key: u64,
        result: Result<Made, Refused>,
    },
}

/// whom a job is for, so that it can be answered without it
#[derive(Clone, Debug)]
enum For {
    Folder,
    Still(StillId),
    Check(String),
    Save,
    Nobody,
    Work(u64),
}

impl For {
    fn refuse(self, e: Refused) -> Option<Answer> {
        match self {
            For::Still(id) => Some(Answer::Still { id, result: Err(e) }),
            For::Check(id) => Some(Answer::Checked { id, result: Err(e) }),
            For::Save => Some(Answer::Saved(false)),
            // an empty folder would be taken for the truth, and look.toml for not there
            For::Folder | For::Nobody => None,
            For::Work(key) => Some(Answer::Work {
                key,
                result: Err(e),
            }),
        }
    }
}

impl Task {
    fn whom(&self) -> For {
        match self {
            Task::Job(Job::Folder) => For::Folder,
            Task::Job(Job::Still { id, .. }) => For::Still(*id),
            Task::Job(Job::Check(id)) => For::Check(id.clone()),
            Task::Job(Job::Save(_)) => For::Save,
            Task::Job(Job::Forget) => For::Nobody,
            Task::Work(key, ..) => For::Work(*key),
        }
    }
    /// does it read a file that came from outside
    fn foreign(&self) -> bool {
        match self {
            Task::Job(Job::Still { spec, .. }) => matches!(spec.file, FileKey::User(..)),
            Task::Job(Job::Check(_)) => true,
            Task::Work(_, foreign, _) => *foreign,
            _ => false,
        }
    }
}

/// What a job has at hand, on the worker's thread.
pub struct Tools {
    folder: Folder,
    shelf: Shelf,
    pub stop: Stop,
    threads: usize,
}

impl Tools {
    fn new(folder: Folder) -> Tools {
        let cores = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1);
        Tools {
            folder,
            shelf: Shelf::default(),
            stop: Stop::new(),
            threads: if cores >= 4 { 2 } else { 1 },
        }
    }

    /// The model behind a key: from the shelf, or read now.
    pub fn load(&mut self, key: &FileKey) -> Result<Arc<Loaded>, Refused> {
        if let Some(l) = self.shelf.get(key) {
            return Ok(l);
        }
        let l = match key {
            FileKey::Body(b) => Loaded::body(b, &self.stop)?,
            FileKey::User(id, _) => {
                let data = self.folder.read(id)?;
                let ours = self.load(&FileKey::Body("a"))?;
                Loaded::user(key.clone(), &data, &ours, &self.stop)?
            }
        };
        let l = Arc::new(l);
        self.shelf.put(l.clone(), SHELF);
        Ok(l)
    }

    fn run(&mut self, job: Task) -> Option<Answer> {
        Some(match job {
            Task::Job(Job::Folder) => Answer::Folder {
                files: self.folder.list(),
                look: (self.folder.look()).map(|t| Saved::parse(&t, builtin::rows())),
            },
            Task::Job(Job::Save(text)) => Answer::Saved(self.folder.save(&text)),
            Task::Job(Job::Forget) => {
                self.shelf.clear();
                return None;
            }
            Task::Job(Job::Check(id)) => {
                let stamp = self
                    .folder
                    .list()
                    .into_iter()
                    .find(|f| f.id == id)
                    .map(|f| f.stamp);
                let result = stamp
                    .ok_or(Refused::Gone)
                    .and_then(|s| self.load(&FileKey::User(id.clone(), s)));
                Answer::Checked {
                    id,
                    result: result.map(|l| FileSays {
                        name: l.model.name.clone(),
                        credit: l.model.credit.clone(),
                    }),
                }
            }
            Task::Job(Job::Still {
                id,
                spec,
                view,
                height,
                turn,
                stage,
                fx,
            }) => {
                let want = Want {
                    view,
                    height,
                    turn: turn as f32,
                    stage,
                    face: &[],
                    threads: self.threads,
                    fx,
                    gaze: (0.0, 0.0),
                };
                let result = self
                    .load(&spec.file)
                    .and_then(|l| still::draw(&l, &spec.dress(&l), &want, &self.stop));
                Answer::Still { id, result }
            }
            Task::Work(key, _, work) => Answer::Work {
                key,
                result: work(self),
            },
        })
    }
}

struct Running {
    serial: u64,
    stop: Stop,
    whom: For,
}

struct State {
    queue: VecDeque<Task>,
    running: Option<Running>,
    serial: u64,
    /// a thread of an older one is not listened to any more
    generation: u64,
    /// a thread of this generation is there
    alive: bool,
    given_up: u32,
    answers: Vec<Answer>,
}

struct Shared {
    state: Mutex<State>,
    bell: Condvar,
    folder: Folder,
    wake: Wake,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        // a panic is caught before it gets here; the state is whole in any case
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The caller's end. Cheap to copy: the host's half and the card's half both have one.
#[derive(Clone)]
pub struct Worker {
    shared: Arc<Shared>,
    _last: Arc<Last>,
}

/// ends the thread when nobody holds a `Worker` any more
struct Last(Arc<Shared>);

impl Drop for Last {
    fn drop(&mut self) {
        let mut s = self.0.lock();
        s.generation += 1;
        s.queue.clear();
        if let Some(r) = &s.running {
            r.stop.stop();
        }
        self.0.bell.notify_all();
    }
}

impl Worker {
    /// The thread is made when the first job comes.
    pub fn new(folder: Folder, wake: Wake) -> Worker {
        let state = State {
            queue: VecDeque::new(),
            running: None,
            serial: 0,
            generation: 0,
            alive: false,
            given_up: 0,
            answers: vec![],
        };
        let shared = Arc::new(Shared {
            state: Mutex::new(state),
            bell: Condvar::new(),
            folder,
            wake,
        });
        Worker {
            _last: Arc::new(Last(shared.clone())),
            shared,
        }
    }

    pub fn folder(&self) -> &Folder {
        &self.shared.folder
    }

    /// Puts a job down. Returns at once.
    pub fn push(&self, t: Task) {
        let mut s = self.shared.lock();
        let refuse = match () {
            _ if t.foreign() && s.given_up >= GIVEN_UP => Some(Refused::Stopped),
            _ if s.queue.len() >= QUEUE => Some(Refused::Failed),
            _ if !s.alive && !start(&self.shared, &mut s) => Some(Refused::Failed),
            _ => None,
        };
        match refuse {
            Some(e) => {
                s.answers.extend(t.whom().refuse(e));
                drop(s);
                (self.shared.wake)();
            }
            None => {
                s.queue.push_back(t);
                drop(s);
                self.shared.bell.notify_one();
            }
        }
    }

    /// takes back what is still waiting and nobody needs any more
    pub fn cancel(&self, drop_it: impl Fn(&Job) -> bool) {
        self.shared
            .lock()
            .queue
            .retain(|t| !matches!(t, Task::Job(j) if drop_it(j)));
    }

    pub fn answers(&self) -> Vec<Answer> {
        std::mem::take(&mut self.shared.lock().answers)
    }

    /// Is it at something, or has it something to say that nobody has taken yet? Then somebody has
    /// to look after it.
    pub fn busy(&self) -> bool {
        let s = self.shared.lock();
        s.running.is_some() || !s.queue.is_empty() || !s.answers.is_empty()
    }

    /// threads that were left alone
    pub fn given_up(&self) -> u32 {
        self.shared.lock().given_up
    }

    /// The watchdog's look: is the running job the one it saw `since`? Then it is given up.
    fn give_up(&self, serial: u64) -> bool {
        let mut s = self.shared.lock();
        let Some(r) = s.running.take_if(|r| r.serial == serial) else {
            return false;
        };
        r.stop.stop();
        s.generation += 1;
        s.given_up += 1;
        s.alive = false;
        s.answers.extend(r.whom.refuse(Refused::Stopped));
        // what waits and reads a file of the user's is not begun any more, once there were too many
        // of these
        if s.given_up >= GIVEN_UP {
            let (out, rest) = std::mem::take(&mut s.queue)
                .into_iter()
                .partition::<VecDeque<_>, _>(|t| t.foreign());
            s.queue = rest;
            s.answers.extend(
                out.into_iter()
                    .filter_map(|t| t.whom().refuse(Refused::Stopped)),
            );
        }
        if !s.queue.is_empty() && !start(&self.shared, &mut s) {
            let out = std::mem::take(&mut s.queue);
            s.answers.extend(
                out.into_iter()
                    .filter_map(|t| t.whom().refuse(Refused::Failed)),
            );
        }
        drop(s);
        (self.shared.wake)();
        true
    }

    /// the number of the job it is at
    pub fn running(&self) -> Option<u64> {
        self.shared.lock().running.as_ref().map(|r| r.serial)
    }
}

/// Watches a worker by the caller's clock: `look` every second or so while `Worker::busy`.
#[derive(Default)]
pub struct Watchdog {
    seen: Option<(u64, f64)>,
}

impl Watchdog {
    /// True when a job was given up just now.
    pub fn look(&mut self, w: &Worker, now: f64) -> bool {
        match (w.running(), self.seen) {
            (None, _) => self.seen = None,
            (Some(s), Some((t, since))) if s == t => {
                if now - since > limits::JOB_SECONDS {
                    self.seen = None;
                    return w.give_up(s);
                }
            }
            (Some(s), _) => self.seen = Some((s, now)),
        }
        false
    }
}

fn start(shared: &Arc<Shared>, s: &mut State) -> bool {
    let (me, generation) = (shared.clone(), s.generation);
    let made = std::thread::Builder::new()
        .name("lco-avatar".into())
        .stack_size(STACK)
        .spawn(move || run(&me, generation));
    s.alive = made.is_ok();
    s.alive
}

fn run(shared: &Shared, generation: u64) {
    let mut tools = Tools::new(shared.folder.clone());
    loop {
        let (task, whom) = {
            let mut s = shared.lock();
            loop {
                if s.generation != generation {
                    return;
                }
                if let Some(t) = s.queue.pop_front() {
                    tools.stop = Stop::new();
                    s.serial += 1;
                    let whom = t.whom();
                    s.running = Some(Running {
                        serial: s.serial,
                        stop: tools.stop.clone(),
                        whom: whom.clone(),
                    });
                    break (t, whom);
                }
                s = shared.bell.wait(s).unwrap_or_else(PoisonError::into_inner);
            }
        };
        let answer = match catch_unwind(AssertUnwindSafe(|| tools.run(task))) {
            Ok(a) => a,
            Err(_) => {
                // whatever it was about to put on the shelf may be half done
                tools.shelf.clear();
                whom.refuse(Refused::Failed)
            }
        };
        {
            let mut s = shared.lock();
            if s.generation != generation {
                return;
            }
            s.running = None;
            s.answers.extend(answer);
        }
        (shared.wake)();
    }
}
