//! The worker and the folder: nothing runs on the caller's thread, a panic and a job that hangs end
//! as answers, and look.toml is the only file that is ever written.
mod common;
use common::{bad, glb};
use lco_avatar::cast::OwnFile;
use lco_avatar::choices::Use;
use lco_avatar::folder::Folder;
use lco_avatar::host::{Job, StillId};
use lco_avatar::limits;
use lco_avatar::loaded::FileKey;
use lco_avatar::look::{Stage, View};
use lco_avatar::refused::Refused;
use lco_avatar::still::Spec;
use lco_avatar::worker::{
    Answer, GIVEN_UP, Made, QUEUE, Task, Tools, Wake, Watchdog, Work, Worker,
};
use std::collections::BTreeMap;
use std::os::unix::fs::{FileTypeExt, PermissionsExt, symlink};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn quiet() -> Wake {
    Arc::new(|| {})
}

fn worker(dir: &Path) -> Worker {
    Worker::new(Folder::new(dir), quiet())
}

fn work(f: impl FnOnce(&mut Tools) -> Result<Made, Refused> + Send + 'static) -> Work {
    Box::new(f)
}

/// waits for so many answers, and no longer than half a minute
fn wait(w: &Worker, n: usize) -> Vec<Answer> {
    let t = Instant::now();
    let mut out = vec![];
    while out.len() < n && t.elapsed() < Duration::from_secs(30) {
        out.extend(w.answers());
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(out.len() >= n, "{} of {n} answers", out.len());
    out
}

fn until(what: &str, f: impl Fn() -> bool) {
    let t = Instant::now();
    while !f() {
        assert!(t.elapsed() < Duration::from_secs(30), "{what}");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// a job that hangs until the other end is dropped, whatever it is told
fn hanging(foreign: bool, key: u64) -> (Task, Sender<()>) {
    let (tx, rx): (Sender<()>, Receiver<()>) = channel();
    let t = Task::Work(
        key,
        foreign,
        work(move |_| {
            let _ = rx.recv();
            Ok(Box::new(()))
        }),
    );
    (t, tx)
}

fn still(id: u32, spec: Spec, height: u32) -> Task {
    Task::Job(Job::Still {
        id: StillId(id),
        spec,
        view: View::Body,
        height,
        turn: 0,
        stage: Stage::default(),
        fx: Default::default(),
    })
}

// ---- the worker

#[test]
fn avatar_worker_runs_beside_the_caller() {
    let dir = tempfile::tempdir().expect("a folder");
    let woken = Arc::new(Mutex::new(vec![]));
    let on = woken.clone();
    let w = Worker::new(
        Folder::new(dir.path()),
        Arc::new(move || on.lock().expect("a list").push(std::thread::current().id())),
    );
    let me = std::thread::current().id();
    let (go, wait_for_it) = channel::<()>();
    w.push(Task::Work(
        1,
        false,
        work(move |_| {
            // whoever put the job down has gone on: nobody else says "go"
            wait_for_it
                .recv_timeout(Duration::from_secs(20))
                .map_err(|_| Refused::Failed)?;
            Ok(Box::new(std::thread::current().id()))
        }),
    ));
    w.push(Task::Job(Job::Folder));
    w.push(still(1, Spec::nobody(), 256));
    assert!(w.busy());
    go.send(()).expect("it waits");
    let got = wait(&w, 3);
    match &got[0] {
        Answer::Work {
            key: 1,
            result: Ok(b),
        } => {
            let id = b
                .downcast_ref::<std::thread::ThreadId>()
                .expect("a thread's id");
            assert_ne!(*id, me, "on a thread of its own");
            // the last call comes after its answer
            until("woken", || woken.lock().expect("a list").len() == 3);
            assert!(
                woken.lock().expect("a list").iter().all(|t| t == id),
                "one call for every answer, on that thread"
            );
        }
        a => panic!("{a:?}"),
    }
    assert!(
        matches!(&got[1], Answer::Folder { files, look: None } if files.is_empty()),
        "in the order they were put down"
    );
    match &got[2] {
        Answer::Still {
            id: StillId(1),
            result: Ok(s),
        } => assert!(s.h == 256 && s.px.iter().any(|x| *x > 0)),
        a => panic!("{a:?}"),
    }
    until("idle again", || !w.busy());
}

/// All that the caller's thread pays: neither the figure (20 ms) nor the still (17 ms and more) is
/// made on it.
#[test]
fn avatar_worker_costs_the_caller_nothing() {
    let dir = tempfile::tempdir().expect("a folder");
    let w = worker(dir.path());
    let t = common::cpu();
    for k in 0..20 {
        w.push(still(k, Spec::nobody(), 700));
    }
    let mine = common::cpu() - t;
    assert!(mine < 0.05, "{mine}");
    assert_eq!(wait(&w, 20).len(), 20);
}

#[test]
fn avatar_worker_survives_a_panic() {
    let dir = tempfile::tempdir().expect("a folder");
    let w = worker(dir.path());
    for k in 0..40 {
        w.push(Task::Work(
            k,
            k % 2 == 0,
            work(move |_| {
                if k % 2 == 0 {
                    panic!("job {k}")
                } else {
                    Ok(Box::new(k))
                }
            }),
        ));
    }
    for (k, a) in wait(&w, 40).into_iter().enumerate() {
        match a {
            Answer::Work { key, result } if key == k as u64 => {
                assert_eq!(result.err(), (k % 2 == 0).then_some(Refused::Failed))
            }
            a => panic!("{a:?}"),
        }
    }
    assert_eq!(w.given_up(), 0);
    // in the middle of a still too: the figure is read anew afterwards
    w.push(still(1, Spec::nobody(), 64));
    w.push(Task::Work(
        99,
        false,
        work(|t| {
            t.load(&FileKey::Body("a"))?;
            panic!("with a figure in its hand")
        }),
    ));
    w.push(still(2, Spec::nobody(), 64));
    let got = wait(&w, 3);
    assert!(
        matches!(&got[0], Answer::Still { result: Ok(_), .. })
            && matches!(
                &got[1],
                Answer::Work {
                    result: Err(Refused::Failed),
                    ..
                }
            )
            && matches!(&got[2], Answer::Still { result: Ok(_), .. })
    );
}

#[test]
fn avatar_worker_gives_up_a_job_that_hangs() {
    let dir = tempfile::tempdir().expect("a folder");
    let w = worker(dir.path());
    let (t, free) = hanging(false, 1);
    w.push(t);
    w.push(Task::Work(2, false, work(|_| Ok(Box::new(())))));
    until("it runs", || w.running().is_some());
    let mut dog = Watchdog::default();
    // the clock is the caller's; the first look begins to count
    assert!(!dog.look(&w, 1000.0));
    for s in 1..=20 {
        assert!(!dog.look(&w, 1000.0 + s as f64), "{s}");
    }
    assert!(w.answers().is_empty() && w.given_up() == 0);
    assert_eq!(limits::JOB_SECONDS, 20.0);
    assert!(dog.look(&w, 1020.1), "more than twenty seconds");
    assert_eq!(w.given_up(), 1);
    let got = wait(&w, 2);
    assert!(matches!(
        got[0],
        Answer::Work {
            key: 1,
            result: Err(Refused::Stopped)
        }
    ));
    assert!(
        matches!(
            got[1],
            Answer::Work {
                key: 2,
                result: Ok(_)
            }
        ),
        "the next one goes on, on another thread"
    );
    // what the old one says at last is not listened to
    drop(free);
    std::thread::sleep(Duration::from_millis(50));
    assert!(w.answers().is_empty());
    assert!(!dog.look(&w, 2000.0));
}

#[test]
fn avatar_worker_looks_at_the_job_and_not_at_the_thread() {
    let dir = tempfile::tempdir().expect("a folder");
    let w = worker(dir.path());
    let mut dog = Watchdog::default();
    // many short jobs, each of which begins between two looks: nobody is given up, however long it
    // all takes
    for k in 0..30u64 {
        let (t, free) = hanging(true, k);
        w.push(t);
        until("it runs", || w.running().is_some());
        assert!(!dog.look(&w, 15.0 * k as f64));
        drop(free);
        wait(&w, 1);
    }
    assert_eq!(w.given_up(), 0);
}

#[test]
fn avatar_worker_stops_reading_files_after_three() {
    let dir = tempfile::tempdir().expect("a folder");
    let w = worker(dir.path());
    let mut dog = Watchdog::default();
    let mut held = vec![];
    for k in 0..GIVEN_UP as u64 {
        let (t, free) = hanging(true, k);
        held.push(free);
        w.push(t);
        // a still of a file waits behind it
        w.push(still(k as u32, Spec::file("0000000000000000", 1), 64));
        until("it runs", || w.running().is_some());
        assert!(!dog.look(&w, 0.0));
        assert!(dog.look(&w, 20.5));
        let got = wait(&w, 2);
        assert!(matches!(
            got[0],
            Answer::Work {
                result: Err(Refused::Stopped),
                ..
            }
        ));
        let want = if k + 1 < GIVEN_UP as u64 {
            Refused::Gone
        } else {
            Refused::Stopped
        };
        assert!(
            matches!(&got[1], Answer::Still { result: Err(e), .. } if *e == want),
            "{:?}",
            got[1]
        );
        until("idle", || !w.busy());
    }
    assert_eq!(w.given_up(), GIVEN_UP);
    // no file of the user any more
    w.push(Task::Job(Job::Check("0000000000000000".into())));
    w.push(still(7, Spec::file("0000000000000000", 1), 64));
    w.push(Task::Work(8, true, work(|_| Ok(Box::new(())))));
    for a in wait(&w, 3) {
        match a {
            Answer::Checked {
                result: Err(Refused::Stopped),
                ..
            }
            | Answer::Still {
                result: Err(Refused::Stopped),
                ..
            }
            | Answer::Work {
                result: Err(Refused::Stopped),
                ..
            } => {}
            a => panic!("{a:?}"),
        }
    }
    // our own figure goes on, and so does the folder
    w.push(still(9, Spec::nobody(), 64));
    w.push(Task::Job(Job::Folder));
    let got = wait(&w, 2);
    assert!(
        matches!(&got[0], Answer::Still { result: Ok(_), .. })
            && matches!(got[1], Answer::Folder { .. })
    );
}

#[test]
fn avatar_worker_tells_a_job_to_stop() {
    let dir = tempfile::tempdir().expect("a folder");
    let w = worker(dir.path());
    let ended = Arc::new(AtomicUsize::new(0));
    let e = ended.clone();
    w.push(Task::Work(
        1,
        true,
        work(move |t| {
            while !t.stop.stopped() {
                std::thread::sleep(Duration::from_millis(1));
            }
            e.store(1, Ordering::SeqCst);
            Err(Refused::Stopped)
        }),
    ));
    until("it runs", || w.running().is_some());
    let mut dog = Watchdog::default();
    dog.look(&w, 0.0);
    assert!(dog.look(&w, 21.0));
    until("it was told", || ended.load(Ordering::SeqCst) == 1);
    // the next job has a flag of its own
    w.push(Task::Work(
        2,
        true,
        work(|t| {
            if t.stop.stopped() {
                Err(Refused::Stopped)
            } else {
                Ok(Box::new(()))
            }
        }),
    ));
    let got = wait(&w, 2);
    assert!(
        matches!(
            got[1],
            Answer::Work {
                key: 2,
                result: Ok(_)
            }
        ),
        "{got:?}"
    );
}

#[test]
fn avatar_worker_keeps_a_short_queue() {
    let dir = tempfile::tempdir().expect("a folder");
    let w = worker(dir.path());
    let (t, free) = hanging(false, 0);
    w.push(t);
    until("it runs", || w.running().is_some());
    for k in 1..=QUEUE as u64 + 50 {
        w.push(Task::Work(k, false, work(move |_| Ok(Box::new(k)))));
    }
    let refused = w.answers();
    assert_eq!(refused.len(), 50);
    assert!(refused.iter().all(
        |a| matches!(a, Answer::Work { key, result: Err(Refused::Failed) } if *key > QUEUE as u64)
    ));
    // a folder that cannot be looked into is no empty folder: there is no answer at all
    w.push(Task::Job(Job::Folder));
    w.push(Task::Job(Job::Forget));
    assert!(w.answers().is_empty());
    w.push(Task::Job(Job::Save("x".into())));
    assert!(matches!(w.answers()[..], [Answer::Saved(false)]));
    drop(free);
    assert_eq!(wait(&w, QUEUE + 1).len(), QUEUE + 1);
}

#[test]
fn avatar_worker_takes_back_what_nobody_needs() {
    let dir = tempfile::tempdir().expect("a folder");
    let w = worker(dir.path());
    let (t, free) = hanging(false, 0);
    w.push(t);
    until("it runs", || w.running().is_some());
    for k in 0..10 {
        w.push(still(k, Spec::nobody(), 64));
    }
    w.cancel(|j| matches!(j, Job::Still { id, .. } if id.0 % 2 == 0));
    drop(free);
    let ids: Vec<u32> = wait(&w, 6)
        .iter()
        .filter_map(|a| {
            if let Answer::Still { id, .. } = a {
                Some(id.0)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(ids, [1, 3, 5, 7, 9]);
}

#[test]
fn avatar_worker_ends_with_its_last_owner() {
    let dir = tempfile::tempdir().expect("a folder");
    let token = Arc::new(());
    let t = token.clone();
    let w = Worker::new(Folder::new(dir.path()), Arc::new(move || drop(t.clone())));
    assert_eq!(
        Arc::strong_count(&token),
        2,
        "no thread before the first job"
    );
    let other = w.clone();
    w.push(Task::Work(1, false, work(|_| Ok(Box::new(())))));
    wait(&w, 1);
    drop(w);
    std::thread::sleep(Duration::from_millis(20));
    assert_eq!(
        Arc::strong_count(&token),
        2,
        "the other owner is still there"
    );
    other.push(Task::Work(2, false, work(|_| Ok(Box::new(())))));
    wait(&other, 1);
    drop(other);
    until("the thread has ended", || Arc::strong_count(&token) == 1);

    // and while it is at something, and something else waits: that is not begun any more
    let begun = Arc::new(AtomicUsize::new(0));
    let t = token.clone();
    let w = Worker::new(Folder::new(dir.path()), Arc::new(move || drop(t.clone())));
    let b = begun.clone();
    w.push(Task::Work(
        1,
        false,
        work(move |t| {
            b.fetch_add(1, Ordering::SeqCst);
            while !t.stop.stopped() {
                std::thread::sleep(Duration::from_millis(1));
            }
            Err(Refused::Stopped)
        }),
    ));
    let b = begun.clone();
    w.push(Task::Work(
        2,
        false,
        work(move |_| {
            b.fetch_add(1, Ordering::SeqCst);
            Ok(Box::new(()))
        }),
    ));
    until("it runs", || begun.load(Ordering::SeqCst) == 1);
    drop(w);
    until("the thread has ended", || Arc::strong_count(&token) == 1);
    assert_eq!(begun.load(Ordering::SeqCst), 1);
}

#[test]
fn avatar_worker_keeps_a_figure_and_forgets_it() {
    let dir = tempfile::tempdir().expect("a folder");
    let w = worker(dir.path());
    let seen = |w: &Worker| {
        w.push(Task::Work(
            1,
            false,
            work(|t| Ok(Box::new(Arc::as_ptr(&t.load(&FileKey::Body("a"))?) as usize))),
        ));
        match wait(w, 1).pop() {
            Some(Answer::Work { result: Ok(b), .. }) => *b.downcast::<usize>().expect("an address"),
            a => panic!("{a:?}"),
        }
    };
    let weak = {
        w.push(Task::Work(
            1,
            false,
            work(|t| Ok(Box::new(Arc::downgrade(&t.load(&FileKey::Body("a"))?)))),
        ));
        match wait(&w, 1).pop() {
            Some(Answer::Work { result: Ok(b), .. }) => *b
                .downcast::<std::sync::Weak<lco_avatar::loaded::Loaded>>()
                .expect("a figure"),
            a => panic!("{a:?}"),
        }
    };
    assert_eq!(seen(&w), seen(&w), "read once");
    assert!(weak.upgrade().is_some());
    w.push(Task::Job(Job::Forget));
    until("forgotten", || !w.busy());
    assert!(weak.upgrade().is_none(), "nothing of it is left");
    // after a panic nothing of what was there is used again: it may be half done
    let load = || work(|t| Ok(Box::new(t.load(&FileKey::Body("a"))?)));
    let take = |w: &Worker| match wait(w, 1).pop() {
        Some(Answer::Work { result: Ok(b), .. }) => *b
            .downcast::<Arc<lco_avatar::loaded::Loaded>>()
            .expect("a figure"),
        a => panic!("{a:?}"),
    };
    w.push(Task::Work(1, false, load()));
    let first = take(&w);
    w.push(Task::Work(2, false, work(|_| panic!("a job that fails"))));
    assert!(matches!(
        wait(&w, 1)[..],
        [Answer::Work {
            key: 2,
            result: Err(Refused::Failed)
        }]
    ));
    w.push(Task::Work(3, false, load()));
    assert!(!Arc::ptr_eq(&first, &take(&w)));
}

/// What is kept between two jobs has an upper end; one figure is always kept, however large.
#[test]
fn avatar_worker_keeps_no_more_than_it_may() {
    use lco_avatar::loaded::{Loaded, Shelf};
    let body = |b| Arc::new(Loaded::body(b, &lco_avatar::refused::Stop::new()).expect("a body"));
    let (a, b) = (body("a"), body("b"));
    let both = a.bytes() + b.bytes();
    let names =
        |s: &mut Shelf| [FileKey::Body("a"), FileKey::Body("b")].map(|k| s.get(&k).is_some());
    for (most, want) in [
        (both, [true, true]),
        (both - 1, [false, true]),
        (1, [false, true]),
    ] {
        let mut s = Shelf::default();
        s.put(a.clone(), most);
        s.put(b.clone(), most);
        assert_eq!(names(&mut s), want, "{most} of {both} bytes");
        assert!(s.bytes() <= most.max(b.bytes()));
    }
    // who was used last stays
    let mut s = Shelf::default();
    s.put(a.clone(), both);
    s.put(b.clone(), both);
    s.get(&FileKey::Body("a"));
    let mut c = Loaded::body("b", &lco_avatar::refused::Stop::new()).expect("a body");
    c.key = FileKey::User("c".into(), 1);
    s.put(Arc::new(c), both);
    assert_eq!(names(&mut s), [a.bytes() <= both - b.bytes(), false]);
}

// ---- the folder

fn names(f: &Folder) -> Vec<String> {
    f.list().into_iter().map(|f| f.label).collect()
}

fn older(p: &Path, seconds: u64) {
    let f = std::fs::File::options()
        .write(true)
        .open(p)
        .expect("the file");
    f.set_modified(std::time::SystemTime::now() - Duration::from_secs(seconds))
        .expect("a time");
}

#[test]
fn avatar_worker_folder_lists_files_and_nothing_else() {
    let outside = tempfile::tempdir().expect("a folder");
    let d = tempfile::tempdir().expect("a folder");
    let f = Folder::new(d.path());
    let put = |name: &str, s: u64| {
        let p = d.path().join(name);
        std::fs::write(&p, b"x").expect("a file");
        older(&p, s);
    };
    put("one.glb", 50);
    put("Two.VRM", 40);
    put("three.GlB", 30);
    put(".hidden.glb", 1);
    put("four.gltf", 1);
    put("five.glb.txt", 1);
    put("glb", 1);
    put("look.toml", 1);
    std::fs::create_dir(d.path().join("folder.glb")).expect("a folder");
    std::fs::write(d.path().join("folder.glb/inside.glb"), b"x").expect("a file");
    std::fs::write(outside.path().join("secret.glb"), b"x").expect("a file");
    symlink(outside.path().join("secret.glb"), d.path().join("link.glb")).expect("a link");
    symlink(outside.path(), d.path().join("link-to-folder.glb")).expect("a link");
    symlink(d.path().join("one.glb"), d.path().join("link-inside.glb")).expect("a link");
    symlink("nowhere", d.path().join("broken.glb")).expect("a link");
    let pipe = d.path().join("pipe.glb");
    assert!(
        std::process::Command::new("mkfifo")
            .arg(&pipe)
            .status()
            .is_ok_and(|s| s.success())
    );
    assert!(
        std::fs::metadata(&pipe)
            .expect("the pipe")
            .file_type()
            .is_fifo()
    );
    let _socket =
        std::os::unix::net::UnixListener::bind(d.path().join("socket.glb")).expect("a socket");
    assert_eq!(names(&f), ["three", "Two", "one"], "newest first");
    // no such folder, and one that cannot be read
    assert!(Folder::new(d.path().join("none")).list().is_empty());
    let shut = d.path().join("shut");
    std::fs::create_dir(&shut).expect("a folder");
    std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o000)).expect("the rights");
    assert!(Folder::new(&shut).list().is_empty());
    std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o700)).expect("the rights");
}

#[test]
fn avatar_worker_folder_lists_twelve() {
    let d = tempfile::tempdir().expect("a folder");
    for k in 0..40 {
        let p = d.path().join(format!("f{k:02}.glb"));
        std::fs::write(&p, b"x").expect("a file");
        older(&p, 1000 + k);
    }
    let l = Folder::new(d.path()).list();
    assert_eq!(
        l.iter().map(|f| f.label.as_str()).collect::<Vec<_>>(),
        (0..12).map(|k| format!("f{k:02}")).collect::<Vec<_>>()
    );
    // an id is a number made of the name: it says nothing about where the file lies and can be
    // nothing else than a number
    assert!(
        l.iter()
            .all(|f| f.id.len() == 16 && f.id.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    let again = Folder::new(d.path()).list();
    assert_eq!(l, again);
    std::fs::write(d.path().join("f03.glb"), b"another").expect("a file");
    let l2: BTreeMap<String, OwnFile> = Folder::new(d.path())
        .list()
        .into_iter()
        .map(|f| (f.label.clone(), f))
        .collect();
    assert_eq!(l2["f03"].id, l[3].id);
    assert_ne!(
        l2["f03"].stamp, l[3].stamp,
        "a file that was replaced is another one"
    );
    // also one that is replaced twice within a second, and is as long as before
    let soon = std::time::SystemTime::now() + Duration::from_secs(100);
    let soon = soon.duration_since(std::time::UNIX_EPOCH).expect("a time");
    let stamp = |ns: u32| {
        std::fs::File::options()
            .write(true)
            .open(d.path().join("f03.glb"))
            .and_then(|f| f.set_modified(std::time::UNIX_EPOCH + Duration::new(soon.as_secs(), ns)))
            .expect("a time");
        Folder::new(d.path()).list()[0].stamp
    };
    assert_eq!(stamp(1000), stamp(1000));
    assert_ne!(stamp(1000), stamp(2000));
}

#[test]
fn avatar_worker_folder_names_are_made_safe() {
    use std::os::unix::ffi::OsStrExt;
    let d = tempfile::tempdir().expect("a folder");
    let put = |b: &[u8]| {
        std::fs::write(d.path().join(std::ffi::OsStr::from_bytes(b)), b"x").expect("a file")
    };
    put("evil\u{202e}blg.exe.glb".as_bytes());
    put(b"a\nb\t<b>c.glb");
    put(&[b"\xff\xfe".as_slice(), b".vrm"].concat());
    put(&[&[b'x'; 200][..], b".glb"].concat());
    let l = Folder::new(d.path()).list();
    assert_eq!(l.len(), 4);
    for f in &l {
        assert!(
            f.label.chars().count() <= limits::NAME
                && !f.label.chars().any(|c| c.is_control() || c == '\u{202e}'),
            "{:?}",
            f.label
        );
        assert!(Folder::new(d.path()).read(&f.id).is_ok());
    }
}

#[test]
fn avatar_worker_folder_reads_only_its_files() {
    let outside = tempfile::tempdir().expect("a folder");
    let d = tempfile::tempdir().expect("a folder");
    let f = Folder::new(d.path());
    std::fs::write(d.path().join("a.glb"), b"hello").expect("a file");
    let id = f.list()[0].id.clone();
    assert_eq!(f.read(&id).as_deref(), Ok(&b"hello"[..]));
    // a file is named by a number and by nothing else
    for x in [
        "",
        "a.glb",
        "../a.glb",
        "/etc/passwd",
        "a",
        "0000000000000000",
        "zzzzzzzzzzzzzzzz",
    ] {
        assert_eq!(f.read(x), Err(Refused::Gone), "{x}");
    }
    // in its place there is a link, a pipe, a folder now
    let p = d.path().join("a.glb");
    std::fs::write(outside.path().join("secret.glb"), b"secret").expect("a file");
    std::fs::remove_file(&p).expect("gone");
    symlink(outside.path().join("secret.glb"), &p).expect("a link");
    assert_eq!(f.read(&id), Err(Refused::Gone));
    std::fs::remove_file(&p).expect("gone");
    assert!(
        std::process::Command::new("mkfifo")
            .arg(&p)
            .status()
            .is_ok_and(|s| s.success())
    );
    assert_eq!(
        f.read(&id),
        Err(Refused::Gone),
        "and it does not wait at the pipe"
    );
    std::fs::remove_file(&p).expect("gone");
    std::fs::create_dir(&p).expect("a folder");
    assert_eq!(f.read(&id), Err(Refused::Gone));
    std::fs::remove_dir(&p).expect("gone");
    assert_eq!(f.read(&id), Err(Refused::Gone));
    // too large: told by its size, not by reading it (the file is a hole of 8 GB)
    let big = std::fs::File::create(&p).expect("a file");
    big.set_len(8 << 30).expect("a size");
    let t = Instant::now();
    assert_eq!(f.read(&id), Err(Refused::TooLarge));
    assert!(t.elapsed() < Duration::from_secs(1));
    big.set_len(limits::FILE as u64 + 1).expect("a size");
    assert_eq!(f.read(&id), Err(Refused::TooLarge));
    big.set_len(limits::FILE as u64).expect("a size");
    assert_eq!(f.read(&id).map(|d| d.len()), Ok(limits::FILE));
    big.set_len(0).expect("a size");
    assert_eq!(f.read(&id), Ok(vec![]));
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o000)).expect("the rights");
    assert_eq!(f.read(&id), Err(Refused::Gone));
}

#[test]
fn avatar_worker_folder_reads_look_toml_carefully() {
    let outside = tempfile::tempdir().expect("a folder");
    let d = tempfile::tempdir().expect("a folder");
    let f = Folder::new(d.path());
    let p = d.path().join("look.toml");
    assert_eq!(f.look(), None);
    std::fs::write(&p, "x = 1\n").expect("a file");
    assert_eq!(f.look().as_deref(), Some("x = 1\n"));
    std::fs::write(&p, "x".repeat(lco_avatar::choices::LOOK_FILE)).expect("a file");
    assert!(f.look().is_some());
    std::fs::write(&p, "x".repeat(lco_avatar::choices::LOOK_FILE + 1)).expect("a file");
    assert_eq!(f.look(), None);
    std::fs::write(&p, [0xff, 0xfe]).expect("a file");
    assert_eq!(f.look(), None);
    std::fs::File::create(&p)
        .expect("a file")
        .set_len(8 << 30)
        .expect("a size");
    assert_eq!(f.look(), None);
    std::fs::remove_file(&p).expect("gone");
    std::fs::write(outside.path().join("x.toml"), "secret = 1\n").expect("a file");
    symlink(outside.path().join("x.toml"), &p).expect("a link");
    assert_eq!(f.look(), None);
    std::fs::remove_file(&p).expect("gone");
    assert!(
        std::process::Command::new("mkfifo")
            .arg(&p)
            .status()
            .is_ok_and(|s| s.success())
    );
    assert_eq!(f.look(), None);
    std::fs::remove_file(&p).expect("gone");
    std::fs::create_dir(&p).expect("a folder");
    assert_eq!(f.look(), None);
}

/// The window's thread is given the looks, not a text: what somebody has put there is taken apart
/// where a panic does no harm and nobody waits.
#[test]
fn avatar_worker_takes_look_toml_apart() {
    let d = tempfile::tempdir().expect("a folder");
    let w = worker(d.path());
    let read = |text: &str| {
        std::fs::write(d.path().join("look.toml"), text).expect("a file");
        w.push(Task::Job(Job::Folder));
        match wait(&w, 1).pop() {
            Some(Answer::Folder { look: Some(s), .. }) => s,
            a => panic!("{a:?}"),
        }
    };
    let s =
        read("use = \"look\"\nmade = true\n[look]\nhair = \"bob\"\n[before]\nuse = \"newest\"\n");
    assert_eq!((s.now.used, s.now.made), (Use::Look, true));
    assert_eq!(s.now.look.0["hair"], "bob");
    assert_eq!(s.before.map(|b| b.used), Some(Use::Newest));
    for bad in [
        String::new(),
        "not toml at all [[[".into(),
        "x = ".to_string() + &"[".repeat(60_000),
        "a.".repeat(30_000) + "b = 1",
        "[a]\n".repeat(12_000),
    ] {
        assert_eq!(read(&bad).now.used, Use::None);
    }
}

/// everything below a folder: name, kind, size or what it holds
fn tree(d: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut stack = vec![d.to_path_buf()];
    while let Some(x) = stack.pop() {
        for e in std::fs::read_dir(&x).expect("a folder").flatten() {
            let m = std::fs::symlink_metadata(e.path()).expect("an entry");
            let name = e
                .path()
                .strip_prefix(d)
                .expect("below it")
                .to_string_lossy()
                .into_owned();
            let says = match () {
                _ if m.is_symlink() => format!(
                    "link to {:?}",
                    std::fs::read_link(e.path()).expect("a link")
                ),
                _ if m.is_dir() => {
                    stack.push(e.path());
                    "folder".to_string()
                }
                _ if m.len() < 10_000 => {
                    format!("{:?}", std::fs::read(e.path()).unwrap_or_default())
                }
                _ => format!("{} bytes", m.len()),
            };
            out.insert(name, says);
        }
    }
    out
}

#[test]
fn avatar_worker_writes_look_toml_and_nothing_else() {
    let home = tempfile::tempdir().expect("a folder");
    let dir = home.path().join("data/avatars");
    let f = Folder::new(&dir);
    assert!(tree(home.path()).is_empty(), "looking makes nothing");
    f.list();
    f.look();
    let _ = f.read("0000000000000000");
    assert!(tree(home.path()).is_empty(), "nor does listing and reading");
    assert!(f.save("a = 1\n"));
    let t = tree(home.path());
    assert_eq!(
        t.keys().collect::<Vec<_>>(),
        ["data", "data/avatars", "data/avatars/look.toml"]
    );
    assert!(f.save("a = 2\n"));
    assert_eq!(f.look().as_deref(), Some("a = 2\n"));
    assert_eq!(tree(home.path()).len(), 3, "nothing is left beside it");

    // links that somebody has laid there are replaced, never written through
    let outside = home.path().join("outside.txt");
    std::fs::write(&outside, "mine").expect("a file");
    std::fs::remove_file(dir.join("look.toml")).expect("gone");
    symlink(&outside, dir.join("look.toml")).expect("a link");
    symlink(&outside, dir.join(".look.toml.new")).expect("a link");
    assert!(f.save("a = 3\n"));
    assert_eq!(std::fs::read_to_string(&outside).expect("the file"), "mine");
    assert!(
        std::fs::symlink_metadata(dir.join("look.toml"))
            .expect("the file")
            .is_file()
    );
    assert!(!dir.join(".look.toml.new").exists());
    // a leftover of a crash
    std::fs::write(dir.join(".look.toml.new"), "half").expect("a file");
    assert!(f.save("a = 4\n"));
    assert_eq!(f.look().as_deref(), Some("a = 4\n"));

    // what cannot be: a folder in its place, a folder that may not be written, a file where the
    // folder should be
    std::fs::remove_file(dir.join("look.toml")).expect("gone");
    std::fs::create_dir_all(dir.join("look.toml/x")).expect("a folder");
    let before = tree(home.path());
    assert!(!f.save("a = 5\n"));
    assert_eq!(tree(home.path()), before);
    std::fs::remove_dir_all(dir.join("look.toml")).expect("gone");
    std::fs::create_dir(dir.join(".look.toml.new")).expect("a folder");
    let before = tree(home.path());
    assert!(!f.save("a = 5\n"));
    assert_eq!(tree(home.path()), before);
    std::fs::remove_dir(dir.join(".look.toml.new")).expect("gone");
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o500)).expect("the rights");
    let before = tree(home.path());
    assert!(!f.save("a = 5\n"));
    assert_eq!(tree(home.path()), before);
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).expect("the rights");
    let file = home.path().join("file");
    std::fs::write(&file, "x").expect("a file");
    assert!(!Folder::new(file.join("avatars")).save("x"));
    assert_eq!(std::fs::read_to_string(&file).expect("the file"), "x");
}

/// Every bad file, in a real folder and through the real worker: an answer for each, the thread
/// lives, and nothing is written.
#[test]
fn avatar_worker_outlives_every_bad_file() {
    let d = tempfile::tempdir().expect("a folder");
    let w = worker(d.path());
    let mut n = 0;
    for b in bad::list() {
        let p = d.path().join("figure.glb");
        std::fs::write(&p, (b.make)()).expect("a file");
        let file = Folder::new(d.path()).list().remove(0);
        let before = tree(d.path());
        w.push(Task::Job(Job::Check(file.id.clone())));
        w.push(still(n, Spec::file(&file.id, file.stamp), 128));
        let got = wait(&w, 2);
        match (&got[0], &got[1]) {
            (Answer::Checked { result: Ok(_), .. }, Answer::Still { result: Ok(s), .. }) => {
                assert_eq!(s.px.len(), (s.w * s.h * 4) as usize)
            }
            (
                Answer::Checked { result: Ok(_), .. },
                Answer::Still {
                    result: Err(Refused::Cover),
                    ..
                },
            ) => {}
            (Answer::Checked { result: Err(a), .. }, Answer::Still { result: Err(b), .. })
                if a == b && *a != Refused::Failed => {}
            x => panic!("{}: {x:?}", b.name),
        }
        assert_eq!(tree(d.path()), before, "{}", b.name);
        std::fs::remove_file(&p).expect("gone");
        n += 1;
    }
    assert!(n > 150 && w.given_up() == 0);
    // and then a good one
    let (mut g, bones) = glb::person(1.0, false);
    glb::vrm(&mut g, &bones, serde_json::json!({}));
    std::fs::write(d.path().join("good.vrm"), g.bytes()).expect("a file");
    let id = Folder::new(d.path()).list()[0].id.clone();
    w.push(Task::Job(Job::Check(id)));
    assert!(
        matches!(&wait(&w, 1)[0], Answer::Checked { result: Ok(s), .. } if s.name == "Test person" && s.credit == "Test person by Somebody")
    );
}
