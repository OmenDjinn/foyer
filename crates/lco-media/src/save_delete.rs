//! Backups of a game are deleted. Ludusavi (0.31) has no command for that, so its list of them (`mapping.yaml`) is changed here. That is
//! done first and the files go after it: what a power cut leaves behind is then in no list, and Ludusavi clears it away
//! with the next backup of the game. SPDX-License-Identifier: GPL-3.0-only
use crate::saves::seconds;
use serde_yaml::Value;
use std::io::Write;
use std::path::{Path, PathBuf};

const LIST: &str = "mapping.yaml";
/// The name of a backup that lies in the game's folder itself: there is only one of it.
const HERE: &str = ".";

/// Which backup: its name, and when it was made (seconds since 1970). The name alone would not do: the one in the game's folder itself
/// is always called the same, and a newer one takes its place.
pub type Which = (String, i64);

fn id(b: &Value) -> &str {
    b.get("name").and_then(Value::as_str).unwrap_or("")
}
fn is(b: &Value, w: &Which) -> bool {
    let at = b.get("when").and_then(Value::as_str).and_then(seconds);
    id(b) == w.0 && at == Some(w.1)
}
fn locked(b: &Value) -> bool {
    b.get("locked").and_then(Value::as_bool) == Some(true)
}
fn small(b: &Value) -> &[Value] {
    let l = b.get("children").and_then(Value::as_sequence);
    l.map(Vec::as_slice).unwrap_or_default()
}
/// Whether this is the name of something in the game's folder, and of nothing else.
fn plain(id: &str) -> bool {
    id == HERE || id.starts_with("backup-") && !id.contains(['/', '\\'])
}

/// What Ludusavi calls the folder of a game's backups when it makes one.
fn folder_of(title: &str) -> String {
    let mut t = title.replace(['\\', '/', ':', '*', '?', '"', '<', '>', '|', '\0'], "_");
    if t.starts_with('.') {
        t.replace_range(..1, "_");
    }
    if t.ends_with('.') {
        t.replace_range(t.len() - 1.., "_");
    }
    t
}
/// Why Ludusavi cannot be asked for the cloud copy of a game whose backups lie in this folder. It names the folder to rclone as a
/// pattern, where some characters mean something else; and when there is no list here any more it looks for the folder it would make.
pub fn no_cloud(dir: &Path, title: &str) -> Option<&'static str> {
    let n = dir.file_name().unwrap_or_default().to_string_lossy();
    if n.contains(['[', ']', '{', '}', '*', '?', '\\']) {
        return Some("the name of its folder would be read as a pattern");
    }
    // (a title without a single letter or digit gets a name made up for it)
    let own = n == folder_of(title) || n.starts_with("ludusavi-renamed-");
    (!own && !dir.join(LIST).exists()).then_some("its folder has a name of its own")
}

/// These backups go, and no others: a whole one only goes with all the small ones that were made on top of it, and nothing goes when one
/// of them is kept for good. `dir`: the game's folder. What is said is how many went.
pub fn delete(dir: &Path, ids: &[Which]) -> Result<usize, String> {
    let file = dir.join(LIST);
    let bad = |e: &dyn std::fmt::Display| format!("The list of its backups could not be read: {e}");
    let t = std::fs::read_to_string(&file).map_err(|e| bad(&e))?;
    let mut v: Value = serde_yaml::from_str(&t).map_err(|e| bad(&e))?;
    let l = v.get_mut("backups").and_then(Value::as_sequence_mut);
    let l = l.ok_or_else(|| bad(&"there are none in it"))?;
    let asked = |b: &Value| ids.iter().any(|i| is(b, i));
    let there: Vec<&Value> = l
        .iter()
        .flat_map(|b| [b].into_iter().chain(small(b)))
        .collect();
    if !ids.iter().all(|i| there.iter().any(|b| is(b, i))) || ids.is_empty() {
        return Err("That backup is not there any more.".into());
    }
    if there.iter().any(|b| asked(b) && locked(b)) {
        return Err("It is kept for good. Let it go first.".into());
    }
    if l.iter().any(|b| asked(b) && !small(b).iter().all(asked)) {
        return Err("There is a newer one that needs it. Look at the backups again.".into());
    }
    if let Some((i, _)) = ids.iter().find(|i| !plain(&i.0)) {
        return Err(format!(
            "\u{201c}{i}\u{201d} is no name of a backup of Ludusavi's."
        ));
    }
    l.retain_mut(|b| {
        if let Some(l) = b.get_mut("children").and_then(Value::as_sequence_mut) {
            l.retain(|c| !asked(c));
        }
        !asked(b)
    });
    let none = l.is_empty();
    let bad = |e: std::io::Error| format!("The list of its backups could not be changed: {e}");
    match none {
        true => std::fs::remove_file(&file).map_err(bad)?,
        false => write(&file, &v).map_err(bad)?,
    }
    let mut left = None;
    for p in ids.iter().flat_map(|i| files(dir, &i.0)) {
        if let Err(e) = remove(&p) {
            tracing::warn!("{}: {e}", p.display());
            left = Some(e);
        }
    }
    if none {
        // (only when nothing else is in it; a link to a folder stays)
        let _ = std::fs::remove_dir(dir);
    }
    match left {
        None => Ok(ids.len()),
        Some(e) => Err(format!("Not all of the files could be deleted: {e}")),
    }
}

/// Whole, in place of the old one.
fn write(file: &Path, v: &Value) -> std::io::Result<()> {
    let t = serde_yaml::to_string(v).map_err(std::io::Error::other)?;
    let new = file.with_extension("yaml.new");
    let mut o = std::fs::File::create(&new)?;
    o.write_all(b"---\n")?;
    o.write_all(t.as_bytes())?;
    o.sync_all()?;
    std::fs::rename(&new, file)
}

/// What a backup consists of.
fn files(dir: &Path, id: &str) -> Vec<PathBuf> {
    if id != HERE {
        return vec![dir.join(id)];
    }
    let l = std::fs::read_dir(dir).into_iter().flatten().flatten();
    l.filter(|e| {
        let n = e.file_name();
        n.to_string_lossy().starts_with("drive-") || n == "registry.yaml" || n == "registry.reg"
    })
    .map(|e| e.path())
    .collect()
}

/// A folder with all that is in it, or a file. What a link leads to stays.
fn remove(p: &Path) -> std::io::Result<()> {
    let r = match std::fs::symlink_metadata(p) {
        Ok(m) if m.is_dir() => std::fs::remove_dir_all(p),
        Ok(_) => std::fs::remove_file(p),
        Err(e) => Err(e),
    };
    match r {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        r => r,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A folder with backups: `list` names them, a small one (">") after the whole one it was made on top of; "!" is kept for good.
    fn game(name: &str, list: &[&str]) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lco-delete-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("a folder");
        let mut l: Vec<serde_json::Value> = vec![];
        for x in list {
            let id = x.trim_start_matches(['>', '!']);
            let files = json!({"/g/1: a.sav": {"hash": "12e4", "size": 9}, "/g/gone": null});
            let mut b = json!({"name": id, "when": "2026-12-02T12:32:06.3Z", "files": files});
            if x.contains('!') {
                b["locked"] = true.into();
            }
            match x.starts_with('>') {
                true => {
                    let whole = l.last_mut().expect("a whole one");
                    whole["children"].as_array_mut().expect("a list").push(b);
                }
                false => {
                    b["children"] = json!([]);
                    l.push(b);
                }
            }
            if id.ends_with(".zip") {
                std::fs::write(d.join(id), "zip").expect("a file");
                continue;
            }
            let at = d.join(if id == HERE { "" } else { id }).join("drive-0/g");
            std::fs::create_dir_all(&at).expect("a folder");
            std::fs::write(at.join("1.sav"), id).expect("a file");
            if id == HERE {
                std::fs::write(d.join("registry.yaml"), "").expect("a file");
            }
        }
        let v = json!({"name": "A: Game", "drives": {"drive-0": ""}, "more": 1, "backups": l});
        let t = serde_yaml::to_string(&v).expect("a list");
        std::fs::write(d.join(LIST), format!("---\n{t}")).expect("a list");
        d
    }
    fn there(d: &Path) -> Vec<String> {
        let l = std::fs::read_dir(d).into_iter().flatten().flatten();
        let mut l: Vec<String> = l.map(|e| e.file_name().to_string_lossy().into()).collect();
        l.sort();
        l
    }
    /// 2 December 2026, 12:32:06, as all of them have it
    const AT: i64 = 1_796_214_726;
    fn ids(l: &[&str]) -> Vec<Which> {
        l.iter().map(|i| (i.to_string(), AT)).collect()
    }
    fn list(d: &Path) -> Value {
        let t = std::fs::read_to_string(d.join(LIST)).expect("a list");
        assert!(t.starts_with("---\n"));
        serde_yaml::from_str(&t).expect("a list")
    }

    #[test]
    fn one_goes_and_the_others_stay_as_they_are() {
        let d = game("one", &["backup-1", "backup-2.zip", "backup-3"]);
        let before = list(&d);
        assert_eq!(delete(&d, &ids(&["backup-2.zip"])), Ok(1));
        assert_eq!(there(&d), ["backup-1", "backup-3", LIST]);
        let mut want = before;
        want["backups"]
            .as_sequence_mut()
            .expect("backups")
            .remove(1);
        assert_eq!(list(&d), want);
        // it is not there a second time
        assert!(delete(&d, &ids(&["backup-2.zip"])).is_err());
    }

    #[test]
    fn a_whole_one_goes_with_all_that_was_made_on_top_of_it() {
        let l = [
            "backup-1",
            ">backup-2-diff",
            ">backup-3-diff",
            "backup-4",
            ">backup-5-diff",
        ];
        let d = game("whole", &l);
        assert_eq!(delete(&d, &ids(&["backup-5-diff"])), Ok(1));
        assert_eq!(
            there(&d),
            [
                "backup-1",
                "backup-2-diff",
                "backup-3-diff",
                "backup-4",
                LIST
            ]
        );
        // one was made since the question was asked: nobody said yes to that
        let e = delete(&d, &ids(&["backup-1", "backup-2-diff"])).expect_err("a third one");
        assert!(e.contains("a newer one"), "{e}");
        assert_eq!(there(&d).len(), 5);
        assert_eq!(
            delete(&d, &ids(&["backup-1", "backup-2-diff", "backup-3-diff"])),
            Ok(3)
        );
        assert_eq!(there(&d), ["backup-4", LIST]);
        assert_eq!(list(&d)["backups"].as_sequence().map(Vec::len), Some(1));
    }

    #[test]
    fn what_is_kept_for_good_stays_and_all_that_was_asked_for_with_it() {
        let d = game(
            "kept",
            &["backup-1", ">!backup-2-diff", "!backup-3", "backup-4"],
        );
        let before = (there(&d), list(&d));
        for l in [
            &["backup-1", "backup-2-diff"][..],
            &["backup-2-diff"],
            &["backup-4", "backup-3"],
        ] {
            let e = delete(&d, &ids(l)).expect_err("kept");
            assert!(e.contains("kept for good"), "{e}");
            assert_eq!((there(&d), list(&d)), before);
        }
        assert!(delete(&d, &ids(&["backup-1"])).is_err());
        assert!(delete(&d, &[]).is_err());
        assert_eq!((there(&d), list(&d)), before);
    }

    #[test]
    fn with_the_last_one_the_folder_goes_unless_there_is_more_in_it() {
        let d = game("last", &["backup-1", ">backup-2-diff", "backup-3"]);
        assert_eq!(
            delete(&d, &ids(&["backup-3", "backup-2-diff", "backup-1"])),
            Ok(3)
        );
        assert!(!d.exists());
        let d = game("more", &[HERE]);
        std::fs::write(d.join("mine.txt"), "").expect("a file");
        assert_eq!(delete(&d, &ids(&[HERE])), Ok(1));
        assert_eq!(there(&d), ["mine.txt"]);
        // a folder that is a link: the link stays, and what is behind it is empty
        let d = game("link", &["backup-1"]);
        let l = d.with_extension("link");
        let _ = std::fs::remove_file(&l);
        std::os::unix::fs::symlink(&d, &l).expect("a link");
        assert_eq!(delete(&l, &ids(&["backup-1"])), Ok(1));
        assert!(l.is_symlink() && there(&d).is_empty());
        let _ = std::fs::remove_file(&l);
    }

    #[test]
    fn the_one_in_the_folder_itself_goes_without_the_others() {
        let d = game("here", &[HERE, ">backup-1-diff", "backup-2"]);
        assert_eq!(delete(&d, &ids(&[HERE, "backup-1-diff"])), Ok(2));
        assert_eq!(there(&d), ["backup-2", LIST]);
    }

    /// The question was asked about another one than the one that has its name now.
    #[test]
    fn a_newer_one_of_the_same_name_stays() {
        let d = game("newer", &[HERE, "backup-2"]);
        let before = (there(&d), list(&d));
        for l in [
            vec![(HERE.to_string(), AT - 60)],
            vec![("backup-2".into(), 0)],
        ] {
            let e = delete(&d, &l).expect_err("another one");
            assert!(e.contains("not there any more"), "{e}");
            assert_eq!((there(&d), list(&d)), before);
        }
        assert_eq!(delete(&d, &ids(&[HERE])), Ok(1));
        assert_eq!(there(&d), ["backup-2", LIST]);
    }

    /// Ludusavi would find nothing of it in the cloud, and that would look as if it had gone from there.
    #[test]
    fn the_cloud_is_not_asked_for_a_folder_it_would_not_find() {
        let at = |n: &str, there: bool| -> PathBuf {
            let d = std::env::temp_dir().join(format!("lco-cloud-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(d.join(n)).expect("a folder");
            if there {
                std::fs::write(d.join(n).join(LIST), "").expect("a list");
            }
            d.join(n)
        };
        // Ludusavi knows the folder by the list in it, whatever it is called
        assert_eq!(no_cloud(&at("My name", true), "A: Game"), None);
        assert!(no_cloud(&at("My name", false), "A: Game").is_some());
        for (n, title) in [
            ("A_ Game_", "A: Game?"),
            ("_hidden_", ".hidden."),
            ("ludusavi-renamed-Pz8_", "???"),
        ] {
            assert_eq!(no_cloud(&at(n, false), title), None, "{n}");
        }
        for n in ["A [x]", "A {x}", "[A", "A*"] {
            assert!(no_cloud(&at(n, true), n).is_some(), "{n}");
        }
    }

    /// The list may come from another computer, or be broken: nothing outside of the game's folder is touched.
    #[test]
    fn a_name_that_leads_elsewhere_is_refused() {
        for bad in ["backup-1/../../x", "..", "", "drive-0", "backup-\\x"] {
            let d = game("bad", &["backup-1"]);
            let mut v = list(&d);
            v["backups"][0]["name"] = bad.into();
            write(&d.join(LIST), &v).expect("a list");
            assert!(delete(&d, &ids(&[bad])).is_err(), "{bad}");
            assert_eq!(there(&d), ["backup-1", LIST], "{bad}");
        }
        // what a link in a backup leads to stays
        let d = game("inside", &["backup-1"]);
        let away = game("away", &["backup-9"]);
        std::os::unix::fs::symlink(&away, d.join("backup-1/drive-0/l")).expect("a link");
        assert_eq!(delete(&d, &ids(&["backup-1"])), Ok(1));
        assert_eq!(there(&away), ["backup-9", LIST]);
        assert!(delete(&d, &ids(&["backup-1"])).is_err());
    }
}
