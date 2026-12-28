use super::*;
use crate::testing::{Pc, files, put, v};
use std::io::Write;

/// A package written by somebody else: these entries, and a list of these files.
fn package(at: &Path, list: &[(&str, &str)], entries: &[(&str, &str, u32)]) {
    let files = list
        .iter()
        .map(|(rel, t)| {
            let e = Entry {
                sha256: sums::of(t.as_bytes()),
                size: t.len() as u64,
            };
            (rel.to_string(), e)
        })
        .collect();
    let l = List {
        format: 1,
        version: v("0.2.0"),
        time: 0,
        notes: String::new(),
        db: 5,
        files,
        by_hand: false,
        manifest: None,
    };
    let mut z = zip::ZipWriter::new(File::create(at).unwrap());
    let o = zip::write::SimpleFileOptions::default();
    z.start_file(LIST, o).unwrap();
    z.write_all(&serde_json::to_vec(&l).unwrap()).unwrap();
    for (name, text, mode) in entries {
        if *mode == 0 {
            z.add_symlink(*name, *text, o).unwrap();
        } else {
            z.start_file(*name, o.unix_permissions(*mode)).unwrap();
            z.write_all(text.as_bytes()).unwrap();
        }
    }
    z.finish().unwrap();
}

const GOOD: [(&str, &str); 3] = [
    ("bin/lutris-console", "p"),
    ("bin/lco-theme", "t"),
    ("bin/lco-steam-env", "s"),
];

fn good() -> Vec<(&'static str, &'static str, u32)> {
    vec![
        ("tree/bin/lutris-console", "p", 0o755),
        ("tree/bin/lco-theme", "t", 0o755),
        ("tree/bin/lco-steam-env", "s", 0o755),
    ]
}

#[test]
fn a_package_that_is_not_what_it_says_is_refused_whole() {
    let t = tempfile::tempdir().unwrap();
    let (zip, sets) = (t.path().join("p.zip"), t.path().join("sets"));
    let run = |list: &[(&str, &str)], entries: &[(&str, &str, u32)]| {
        package(&zip, list, entries);
        let r = unpack(
            &zip,
            &sets,
            &v("0.2.0"),
            1000,
            &AtomicBool::new(false),
            &|_| Ok(()),
        );
        let left = std::fs::read_dir(&sets).map_or(0, Iterator::count);
        assert_eq!(left, usize::from(r.is_ok()), "nothing half stays");
        if let Ok(s) = &r {
            remove(&sets, &s.id).unwrap();
        }
        match r {
            Ok(_) => "taken".to_string(),
            Err(Refused::Package(e)) => e,
            Err(Refused::Disk(e)) => panic!("{e}"),
        }
    };
    assert_eq!(run(&GOOD, &good()), "taken");
    let with = |more: (&'static str, &'static str)| [&GOOD[..], &[more]].concat();
    let and = |more: (&'static str, &'static str, u32)| [good(), vec![more]].concat();
    for (list, entries, says) in [
        // more than the list, less than the list, another content
        (
            GOOD.to_vec(),
            and(("tree/share/lutris-console/helper/x", "x", 0o644)),
            "not in its list",
        ),
        (GOOD.to_vec(), good()[..2].to_vec(), "not in its list"),
        (
            GOOD.to_vec(),
            vec![good()[0], good()[1], ("tree/bin/lco-steam-env", "S", 0o755)],
            "is not what the list says",
        ),
        (
            GOOD.to_vec(),
            vec![
                good()[0],
                good()[1],
                ("tree/bin/lco-steam-env", "sss", 0o755),
            ],
            "longer than it says",
        ),
        // places that are the user's, or nobody's
        (
            with(("share/lutris-console/state.db", "x")),
            and(("tree/share/lutris-console/state.db", "x", 0o644)),
            "not Foyer's",
        ),
        (
            with(("bin/../../.bashrc", "x")),
            and(("tree/bin/../../.bashrc", "x", 0o644)),
            "not Foyer's",
        ),
        // a link
        (
            with(("share/lutris-console/helper/x", "/etc/passwd")),
            and(("tree/share/lutris-console/helper/x", "/etc/passwd", 0)),
            "is not a file",
        ),
        // a program is missing
        (GOOD[..2].to_vec(), good()[..2].to_vec(), "is missing"),
        (GOOD[1..].to_vec(), good()[1..].to_vec(), "has no program"),
    ] {
        let e = run(&list, &entries);
        assert!(e.contains(says), "{e:?}, not {says:?}");
    }
    std::fs::write(&zip, "no zip").unwrap();
    let r = unpack(
        &zip,
        &sets,
        &v("0.2.0"),
        1000,
        &AtomicBool::new(false),
        &|_| Ok(()),
    );
    assert!(matches!(r, Err(Refused::Package(_))));
}

#[test]
fn the_modes_are_ours_whatever_the_package_says() {
    let t = tempfile::tempdir().unwrap();
    let (zip, sets) = (t.path().join("p.zip"), t.path().join("sets"));
    let list = [&GOOD[..], &[("share/lutris-console/helper/x", "x")]].concat();
    let mut e = good();
    e.push(("tree/share/lutris-console/helper/x", "x", 0o4777));
    package(&zip, &list, &e);
    let s = unpack(
        &zip,
        &sets,
        &v("0.2.0"),
        1000,
        &AtomicBool::new(false),
        &|_| Ok(()),
    )
    .unwrap();
    let mode = |rel: &str| std::fs::metadata(s.file(rel)).unwrap().permissions().mode() & 0o7777;
    assert_eq!(mode("share/lutris-console/helper/x"), 0o644);
    assert_eq!(mode(PROGRAM), 0o755);
}

#[test]
fn a_set_that_was_changed_is_seen() {
    let pc = Pc::with(&files("0.1.0", &[]));
    let set = pc.ready("0.2.0", &files("0.2.0", &[]));
    let open = || Set::open(&pc.p.sets(), &set.id);
    assert_eq!(open().unwrap().check(), Ok(()));
    let theme = open().unwrap().file("bin/lco-theme");
    // empty, gone, a link to the same content
    let text = std::fs::read(&theme).unwrap();
    let aside = pc.dir.path().join("aside");
    std::fs::write(&aside, &text).unwrap();
    std::fs::write(&theme, "").unwrap();
    assert!(open().unwrap().check().unwrap_err().contains("lco-theme"));
    std::fs::remove_file(&theme).unwrap();
    assert!(open().unwrap().check().is_err());
    std::os::unix::fs::symlink(&aside, &theme).unwrap();
    assert!(open().unwrap().check().is_err());
    // its list
    let list = pc.p.sets().join(&set.id).join(LIST);
    let t = std::fs::read_to_string(&list).unwrap();
    std::fs::write(&list, t.replace("bin/lco-theme", "bin/lco-other")).unwrap();
    assert!(open().unwrap_err().contains("was changed"));
    for no in [
        "",
        "..",
        ".new",
        "0123",
        "0123456789abcdeF",
        "0123456789abcde/",
    ] {
        assert!(Set::open(&pc.p.sets(), no).unwrap_err().contains("no set"));
    }
}

#[test]
fn a_copy_of_what_is_installed_shares_nothing_with_it() {
    let rel = "share/lutris-console/shipped-nxe/nxe/theme.toml";
    let pc = Pc::with(&files("0.1.0", &[]));
    let at = pc.p.target(rel).unwrap();
    let long_ago = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
    File::options()
        .write(true)
        .open(pc.p.program())
        .unwrap()
        .set_modified(long_ago)
        .unwrap();
    let new = List::parse(
        &serde_json::to_vec(&List {
            format: 1,
            version: v("0.2.0"),
            time: 0,
            notes: String::new(),
            db: 0,
            files: BTreeMap::from([(
                PROGRAM.to_string(),
                Entry {
                    sha256: "0".repeat(64),
                    size: 1,
                },
            )]),
            by_hand: false,
            manifest: None,
        })
        .unwrap(),
    )
    .unwrap();
    let now = Installed {
        version: &v("0.1.0"),
        db: 5,
        release: None,
    };
    let (set, changed) = keep(&pc.p, &pc.p.sets(), &new, &now).unwrap();
    assert!(changed.is_empty());
    assert!(set.list.by_hand);
    assert_eq!(set.list.time, 1_700_000_000, "when it was put in");
    let kept = std::fs::metadata(set.program())
        .unwrap()
        .modified()
        .unwrap();
    assert_eq!(kept, long_ago);
    // somebody writes into the installed file, not over it
    std::fs::write(&at, "mine").unwrap();
    assert_eq!(set.check(), Ok(()));
    // the same content has the same name, another one has another
    let (again, changed) = keep(&pc.p, &pc.p.sets(), &new, &now).unwrap();
    assert_ne!(again.id, set.id);
    assert_eq!(changed, [rel]);
    // one that no installer put there, in the way of the new version's
    let theirs = "share/lutris-console/shipped-nxe/nxe/theirs.slint";
    let mut new = new;
    let e = Entry {
        sha256: "0".repeat(64),
        size: 1,
    };
    new.files.insert(theirs.into(), e);
    put(&pc.p.target(theirs).unwrap(), "somebody's", theirs);
    let (_, changed) = keep(&pc.p, &pc.p.sets(), &new, &now).unwrap();
    assert_eq!(changed, [theirs, rel]);
    prune(&pc.p.sets(), &[&again.id]);
    let left: Vec<_> = std::fs::read_dir(pc.p.sets()).unwrap().flatten().collect();
    assert_eq!(left.len(), 1);
}
