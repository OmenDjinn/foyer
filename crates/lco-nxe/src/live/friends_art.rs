//! The pictures of friends, and of what a notice of Steam tells: fetched once, kept as files that the overlay over a game reads too, and
//! held as pictures only while a list of friends is shown. SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_core::friend_notes::{self as words, Notice, Picture};
use lco_ext::broker::UreqTransport;
use lco_ext::media;
use lco_media::facts::{files, net::Net};
use std::sync::{Arc, mpsc};

/// The files take at most so much; the oldest go first.
const MOST: u64 = 24 << 20;
/// A picture is at most so large.
const PICTURE: usize = 2 << 20;
/// How wide one is on the way to a theme (Steam has them so).
const WIDE: u32 = 184;
/// So many are held around the place in the list.
const HELD: usize = 96;
/// The part of a list that is held moves on in steps of this.
const STEP: usize = 32;
/// Of so many friends the files are there before anybody looks: the overlay over a game fetches none itself.
const AHEAD: usize = 300;
/// So many that cannot be had one after the other: there is no way to them now, and it is tried again after this.
const GIVE_UP: usize = 3;
const AGAIN: Duration = Duration::from_secs(600);

#[derive(Default)]
pub(super) struct Faces {
    /// by Steam's hash; `None`: it could not be had
    held: RefCell<BTreeMap<String, Option<Image>>>,
    asked: RefCell<BTreeSet<String>>,
    jobs: RefCell<Option<mpsc::Sender<String>>>,
    /// one came since the list was sent last
    pub(super) came: Cell<bool>,
    /// whose files were asked for ahead, and that it is not tried again before then
    ahead: RefCell<BTreeSet<String>>,
    wait: Cell<Option<Instant>>,
}

/// The pictures of these friends, and of who wants to be one, that were not asked for ahead yet.
fn ahead(s: &lco_core::social::Social, asked: &BTreeSet<String>) -> Vec<String> {
    let all = s.friends.iter().chain(&s.requests).chain([&s.me]);
    let mut l: Vec<String> = all
        .take(AHEAD)
        .map(|p| &p.pic)
        .filter(|h| words::face_url(h).is_some() && !asked.contains(*h))
        .cloned()
        .collect();
    l.sort();
    l.dedup();
    l
}

/// The file of a friend's picture, fetched when it is not there yet and `net` is given.
fn face(dir: &Path, net: Option<&Net>, hash: &str) -> Option<PathBuf> {
    let (file, url) = words::face_file(dir, hash).zip(words::face_url(hash))?;
    if file.is_file() {
        return Some(file);
    }
    let b = net?.bytes(&url, PICTURE).ok()?;
    media::validate("screenshot", &b).ok()?;
    std::fs::create_dir_all(dir).ok()?;
    // (two threads may fetch the same one)
    static PART: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = PART.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let part = file.with_extension(format!("{n}.part"));
    std::fs::write(&part, &b)
        .and_then(|()| std::fs::rename(&part, &file))
        .ok()?;
    Some(file)
}

fn pixels(file: &Path) -> Option<data::Pixels> {
    let i = image::ImageReader::open(file)
        .ok()?
        .with_guessed_format()
        .ok()?
        .decode()
        .ok()?;
    let i = if i.width() > WIDE {
        i.resize_to_fill(WIDE, WIDE, image::imageops::FilterType::Triangle)
    } else {
        i
    };
    let i = i.into_rgba8();
    Some(data::Pixels {
        w: i.width(),
        h: i.height(),
        px: i.into_raw(),
    })
}

impl Live {
    /// Where the files are. A trial has them beside its made-up friends.
    fn faces_dir(&self) -> PathBuf {
        match self.trial {
            true => self.steam.dir.join("faces"),
            false => words::faces_dir(),
        }
    }

    /// A trial and a test fetch nothing.
    fn faces_net(&self) -> Option<Net> {
        (!self.trial && !cfg!(test))
            .then(|| Net::new(Arc::new(UreqTransport::new(Default::default()))))
    }

    /// The pictures of the friends in `hashes` around `at` are held; what is not there yet is asked for.
    pub(super) fn faces_want<'a>(&self, hashes: impl Iterator<Item = &'a str>, at: usize) {
        let f = &self.friends.faces;
        let from = (at / STEP).saturating_sub(1) * STEP;
        let want: Vec<&str> = hashes
            .enumerate()
            .filter(|(i, h)| (from..from + HELD).contains(i) && !h.is_empty())
            .map(|(_, h)| h)
            .collect();
        f.held
            .borrow_mut()
            .retain(|h, _| want.contains(&h.as_str()));
        for h in want {
            if f.held.borrow().contains_key(h) || !f.asked.borrow_mut().insert(h.into()) {
                continue;
            }
            let mut jobs = f.jobs.borrow_mut();
            let tx = jobs.get_or_insert_with(|| self.faces_worker());
            let _ = tx.send(h.into());
        }
    }

    pub(super) fn face_of(&self, hash: &str) -> Option<Image> {
        self.friends
            .faces
            .held
            .borrow()
            .get(hash)
            .cloned()
            .flatten()
    }

    /// The thread that fetches and reads them, one after the other; it ends when nobody asks any more.
    fn faces_worker(&self) -> mpsc::Sender<String> {
        let (tx, rx) = mpsc::channel::<String>();
        let (dir, net) = (self.faces_dir(), self.faces_net());
        let spawned = std::thread::Builder::new()
            .name("lco-friends-art".into())
            .spawn(move || {
                files::prune_to(&dir, MOST);
                for hash in rx {
                    let p = face(&dir, net.as_ref(), &hash).and_then(|f| pixels(&f));
                    post(move |h| h.face_came(hash, p));
                }
            });
        if let Err(e) = spawned {
            tracing::warn!("friends: no thread for their pictures: {e}");
        }
        tx
    }

    /// The friends are others now: the files of their pictures are fetched once, whether or not anybody looks at the list.
    pub(super) fn faces_ahead(&self) {
        let f = &self.friends.faces;
        let Some(net) = self.faces_net() else {
            return;
        };
        if f.wait.get().is_some_and(|t| t > Instant::now()) {
            return;
        }
        let l = self.with_friends(|c| ahead(c.social(), &f.ahead.borrow()));
        let Some(l) = l.filter(|l| !l.is_empty()) else {
            return;
        };
        f.ahead.borrow_mut().extend(l.iter().cloned());
        let dir = self.faces_dir();
        let spawned = std::thread::Builder::new()
            .name("lco-friends-files".into())
            .spawn(move || {
                let mut without: Vec<String> = vec![];
                let mut left = l.into_iter();
                while without.len() < GIVE_UP
                    && let Some(hash) = left.next()
                {
                    match face(&dir, Some(&net), &hash) {
                        Some(_) => without.clear(),
                        None => without.push(hash),
                    }
                }
                if without.len() == GIVE_UP {
                    without.extend(left);
                    post(move |h| h.faces_later(&without));
                }
            });
        if let Err(e) = spawned {
            tracing::warn!("friends: no thread for the files of their pictures: {e}");
        }
    }

    fn faces_later(&self, l: &[String]) {
        let f = &self.friends.faces;
        f.ahead.borrow_mut().retain(|h| !l.contains(h));
        f.wait.set(Some(Instant::now() + AGAIN));
    }

    fn face_came(&self, hash: String, p: Option<data::Pixels>) {
        let f = &self.friends.faces;
        if !f.asked.borrow_mut().remove(&hash) {
            return;
        }
        let i = p.map(|p| {
            Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
                &p.px, p.w, p.h,
            ))
        });
        f.held.borrow_mut().insert(hash, i);
        f.came.set(true);
    }

    /// No list of friends is shown any more.
    pub(super) fn faces_drop(&self) {
        let f = &self.friends.faces;
        *f.jobs.borrow_mut() = None;
        f.held.borrow_mut().clear();
        f.asked.borrow_mut().clear();
        f.came.set(false);
    }

    /// A notice is said once its picture is there, or cannot be had.
    pub(super) fn friends_say_with(self: &Rc<Live>, n: Notice) {
        let file = match &n.picture {
            Picture::None => None,
            Picture::Game(app) => self.key_of_steam(*app).and_then(|k| self.small_of(&k)),
            Picture::Face(h) => {
                match words::face_file(&self.faces_dir(), h).filter(|f| f.is_file()) {
                    Some(f) => Some(f),
                    None => return self.friends_fetch(n),
                }
            }
            Picture::Web(_) => return self.friends_fetch(n),
        };
        self.friends_say(&n, file);
    }

    fn friends_fetch(self: &Rc<Live>, n: Notice) {
        let (dir, net) = (self.faces_dir(), self.faces_net());
        let late = n.clone();
        let spawned = std::thread::Builder::new()
            .name("lco-notice-art".into())
            .spawn(move || {
                let file = match &n.picture {
                    Picture::Face(h) => face(&dir, net.as_ref(), h),
                    Picture::Web(l) => l
                        .iter()
                        .find_map(|u| files::get(&dir, net.as_ref(), "screenshot", u).ok()),
                    _ => None,
                };
                post(move |h| h.friends_say(&n, file));
            });
        if spawned.is_err() {
            self.friends_say(&late, None);
        }
    }
}

#[cfg(test)]
#[path = "friends_art_tests.rs"]
mod tests;
