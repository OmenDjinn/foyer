use super::*;
use crate::fetch::{Net, Source};
use crate::set::{Refused, Set, unpack};
use crate::testing::{Pc, files, put, v};
use std::sync::atomic::AtomicBool;

fn about<'a>(version: &'a Version, notes: &'a str) -> About<'a> {
    About {
        version,
        time: 9,
        notes,
        db: 5,
        url: "https://example.org/v0.2.0/",
        image: None,
        papers: &[],
    }
}

#[test]
fn what_is_packed_is_what_comes_out() {
    let pc = Pc::new();
    let want = files("0.2.0", &[]);
    let out = pc.release("0.2.0", &want);
    let index = Net::default().index(&Source::Folder(out.clone())).unwrap();
    assert_eq!(index.version, v("0.2.0"));
    assert_eq!(index.notes, "New in 0.2.0");
    let p = &index.files[HOME];
    let zip = out.join(&p.url);
    assert_eq!(std::fs::metadata(&zip).unwrap().len(), p.size);
    let sets = pc.dir.path().join("sets");
    let stop = AtomicBool::new(false);
    let set = unpack(&zip, &sets, &index.version, p.unpacked, &stop, &|_| Ok(())).unwrap();
    assert_eq!(set.check(), Ok(()));
    assert_eq!(set.list.files.len(), want.len());
    for (rel, text) in &want {
        assert_eq!(&std::fs::read_to_string(set.file(rel)).unwrap(), text);
    }
    assert_eq!(Set::open(&sets, &set.id).unwrap().list, set.list);
    // the same tree gives the same package
    let again = std::fs::read(&zip).unwrap();
    pc.release("0.2.0", &want);
    assert!(std::fs::read(&zip).unwrap() == again);
    // the index says another version, or less than there is
    let e = unpack(&zip, &sets, &v("0.3.0"), p.unpacked, &stop, &|_| Ok(())).unwrap_err();
    assert_eq!(
        e,
        Refused::Package("it holds 0.2.0 instead of 0.3.0".into())
    );
    assert!(unpack(&zip, &sets, &v("0.2.0"), p.unpacked - 1, &stop, &|_| Ok(())).is_err());
}

#[test]
fn a_tree_with_anything_else_in_it_is_not_packed() {
    let t = tempfile::tempdir().unwrap();
    let (tree, out) = (t.path().join("tree"), t.path().join("out"));
    let version = v("0.2.0");
    let try_it = || pack(&tree, &out, &about(&version, "")).map(|_| ());
    std::fs::create_dir_all(&tree).unwrap();
    assert_eq!(try_it().unwrap_err(), "bin/lutris-console is missing");
    for (rel, text) in files("0.2.0", &[]) {
        put(&tree.join(&rel), &text, &rel);
    }
    assert_eq!(try_it(), Ok(()));
    let state = tree.join("share/lutris-console/state.db");
    std::fs::write(&state, "").unwrap();
    assert!(try_it().unwrap_err().contains("state.db cannot be"));
    std::fs::remove_file(&state).unwrap();
    let link = tree.join("share/lutris-console/shipped-nxe/link");
    std::os::unix::fs::symlink("/etc", &link).unwrap();
    assert!(try_it().unwrap_err().contains("link cannot be"));
}

#[test]
fn notes_that_do_not_fit_are_refused() {
    let t = tempfile::tempdir().unwrap();
    for (rel, text) in files("0.2.0", &[]) {
        put(&t.path().join("tree").join(&rel), &text, &rel);
    }
    let version = v("0.2.0");
    // what can be shown of long notes fits
    let long = "word ".repeat(20_000);
    let made = pack(
        &t.path().join("tree"),
        &t.path().join("out"),
        &about(&version, &long),
    );
    let (_, index) = made.unwrap();
    let i = Index::parse(&std::fs::read(index).unwrap()).unwrap();
    assert!(i.notes.len() < 6100);
    assert_eq!(
        i.files[HOME].url,
        "https://example.org/v0.2.0/Foyer-0.2.0-x86_64.zip"
    );
}

const ARIA: &str = "lib/lutris-console/aria2c/aria2c";

/// A tree with these files, and a paper beside it.
fn tree(at: &Path, files: &crate::testing::Files) -> (PathBuf, PathBuf) {
    for (rel, text) in files {
        put(&at.join("tree").join(rel), text, rel);
    }
    let paper = at.join("LICENSE");
    std::fs::write(&paper, "the licence").unwrap();
    (at.join("tree"), paper)
}

#[test]
fn papers_are_in_the_package_and_not_in_the_update() {
    let t = tempfile::tempdir().unwrap();
    let want = files("0.2.0", &[(ARIA, "#!/bin/sh\n")]);
    let (tree, paper) = tree(t.path(), &want);
    let version = v("0.2.0");
    let papers = [paper];
    let a = About {
        papers: &papers,
        ..about(&version, "New")
    };
    let out = t.path().join("out");
    let (zip, _) = pack(&tree, &out, &a).unwrap();
    let mut z = zip::ZipArchive::new(std::fs::File::open(&zip).unwrap()).unwrap();
    assert_eq!(z.by_name("LICENSE").unwrap().size(), 11);
    // it can be had like any other, though the index names the place it will lie in
    let (index, files) = check(&out).unwrap();
    assert_eq!(files, want.len());
    assert_eq!(
        index.files[HOME].url,
        "https://example.org/v0.2.0/Foyer-0.2.0-x86_64.zip"
    );
    let left: Vec<_> = std::fs::read_dir(&out)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(left.len(), 2, "{left:?}");
    // a folder keeps the paths below its name, and is left out of an update like any paper
    let licences = t.path().join("licences");
    std::fs::create_dir_all(licences.join("aria2")).unwrap();
    std::fs::write(licences.join("aria2/COPYING"), "GPL").unwrap();
    std::fs::write(licences.join("all.txt"), "all of them").unwrap();
    let papers = [licences];
    let a = About {
        papers: &papers,
        ..about(&version, "New")
    };
    let (zip, _) = pack(&tree, &out, &a).unwrap();
    let mut z = zip::ZipArchive::new(std::fs::File::open(&zip).unwrap()).unwrap();
    assert_eq!(z.by_name("licences/aria2/COPYING").unwrap().size(), 3);
    assert_eq!(z.by_name("licences/all.txt").unwrap().size(), 11);
    assert_eq!(check(&out).unwrap().1, want.len());
    // a paper with the name of the list
    let list = t.path().join(LIST);
    std::fs::write(&list, "").unwrap();
    let papers = [list];
    let a = About {
        papers: &papers,
        ..about(&version, "")
    };
    assert!(pack(&tree, &out, &a).unwrap_err().contains("not beside"));
}

#[test]
fn a_release_that_no_pc_would_take_does_not_pass() {
    let t = tempfile::tempdir().unwrap();
    let version = v("0.2.0");
    let out = t.path().join("out");
    // the program says another version than the release
    let mut other = files("0.2.0", &[]);
    let old = files("0.1.0", &[])["bin/lutris-console"].clone();
    other.insert("bin/lutris-console".into(), old);
    let (tree, _) = tree(t.path(), &other);
    let (zip, _) = pack(&tree, &out, &about(&version, "")).unwrap();
    let e = check(&out).unwrap_err();
    assert!(e.contains("0.1.0"), "{e}");
    // a package that was changed after the index was written
    let mut bytes = std::fs::read(&zip).unwrap();
    let at = bytes.len() / 2;
    bytes[at] ^= 1;
    std::fs::write(&zip, bytes).unwrap();
    let e = check(&out).unwrap_err();
    assert!(e.starts_with("Broken"), "{e}");
    std::fs::remove_file(zip).unwrap();
    assert!(check(&out).is_err());
}

/// A PC does without a helper that does not start on it. Where a release is made they all have to be there and to start.
#[test]
fn a_release_brings_all_its_helpers() {
    let version = v("0.2.0");
    let try_it = |more: &[(&str, &str)]| {
        let t = tempfile::tempdir().unwrap();
        let (tree, _) = tree(t.path(), &files("0.2.0", more));
        let out = t.path().join("out");
        pack(&tree, &out, &about(&version, "")).unwrap();
        check(&out).map(|(_, files)| files)
    };
    assert_eq!(try_it(&[(ARIA, "#!/bin/sh\n")]), Ok(7));
    for bad in [&[][..], &[(ARIA, "#!/bin/sh\nexit 127\n")]] {
        assert!(try_it(bad).unwrap_err().contains(ARIA));
    }
}

#[test]
fn an_appimage_is_in_the_index_and_is_tried_like_the_package() {
    let version = v("0.2.0");
    let try_it = |image: &str| {
        let t = tempfile::tempdir().unwrap();
        let (tree, _) = tree(t.path(), &files("0.2.0", &[(ARIA, "#!/bin/sh\n")]));
        let out = t.path().join("out");
        let at = out.join("Foyer-0.2.0-x86_64.AppImage");
        put(&at, image, "bin/x");
        let a = About {
            image: Some(&at),
            ..about(&version, "New")
        };
        pack(&tree, &out, &a).unwrap();
        check(&out)
    };
    let text = &crate::testing::appimage("0.2.0", 3)["bin/lutris-console"];
    let (index, files) = try_it(text).unwrap();
    assert_eq!(files, 7);
    assert_eq!(index.db, 5);
    let p = index.package(true).unwrap();
    assert_eq!(
        p.url,
        "https://example.org/v0.2.0/Foyer-0.2.0-x86_64.AppImage"
    );
    assert_eq!((p.size, p.unpacked), (text.len() as u64, text.len() as u64));
    assert_eq!(p.sha256, crate::sums::of(text.as_bytes()));
    assert_ne!(index.package(false), index.package(true));
    // one of another version
    let e = try_it(&crate::testing::appimage("0.1.0", 3)["bin/lutris-console"]).unwrap_err();
    assert!(
        e.starts_with("the AppImage: ") && e.contains("0.1.0"),
        "{e}"
    );
}
