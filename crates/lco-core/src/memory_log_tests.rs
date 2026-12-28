use super::*;

fn text(f: &Path) -> String {
    fs::read_to_string(f).unwrap()
}

#[test]
fn it_is_on_while_the_file_is_there() {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join(NAME);
    let log = Log::new();
    // nobody looked yet
    log.line("a");
    let look = || log.look(|| Some(d.path().into()));
    // nobody asked for the record: nothing is written, and no file comes
    assert!(!look() && !log.on());
    log.line("b");
    assert!(!file.exists());
    // an empty file starts it
    fs::write(&file, "").unwrap();
    assert!(!log.on() && look() && log.on());
    log.line("c own=1");
    log.line("d");
    let t = text(&file);
    let l: Vec<Vec<&str>> = t.lines().map(|l| l.split(' ').collect()).collect();
    let id = std::process::id().to_string();
    assert_eq!(l.len(), 2);
    // 2026-12-27T14:03:07
    assert_eq!((l[0][0].len(), l[0][1]), (19, id.as_str()));
    assert_eq!((&l[0][2..], &l[1][2..]), (&["c", "own=1"][..], &["d"][..]));
    // deleting it ends it at once, and it does not come back by itself
    fs::remove_file(&file).unwrap();
    log.line("e");
    assert!(!log.on() && !file.exists() && !look());
    // a folder that is not known
    assert!(!Log::new().look(|| None));
}

#[test]
fn a_large_file_loses_its_older_half() {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join(NAME);
    fs::write(&file, "").unwrap();
    for n in 0..100 {
        append(&file, &format!("line {n:03}\n"), 200).unwrap();
        assert!(fs::metadata(&file).unwrap().len() <= 209);
    }
    let t = text(&file);
    // whole lines, the newest ones, none missing in between
    let first: usize = t.lines().next().unwrap()[5..].parse().unwrap();
    let want: String = (first..100).map(|n| format!("line {n:03}\n")).collect();
    assert!(first > 50 && t == want, "{t}");
    // without the file there is an error, and still no file
    fs::remove_file(&file).unwrap();
    let e = append(&file, "x\n", 200).unwrap_err();
    assert_eq!(e.kind(), io::ErrorKind::NotFound);
    assert!(!file.exists());
}

#[test]
fn what_nobody_uses_is_the_rest() {
    let stat =
        "anon 100\nfile 1000\nkernel 20\nkernel_stack 7\nshmem 30\nfile_mapped 5\nanon_thp 60\n";
    let of = |held, unused| {
        Some(Group {
            held,
            unused,
            shared: 30,
        })
    };
    // 970 are files
    assert_eq!(group("1190\n", stat), of(220, 70));
    // 50 of the 100 came back from the swap and keep their place there: counted as files as well
    let back = stat.replace("1000", "1050") + "swapcached 50\n";
    assert_eq!(group("1190\n", &back), of(220, 70));
    // the kernel counts them one after the other: never below nothing
    assert_eq!(group("1100\n", stat), of(130, 0));
    assert_eq!(group("", stat), None);
    assert_eq!(group("1190", "anon 100\n"), None);
    let p = group_dir("0::/user.slice/app.slice/app-x@1.service\n").unwrap();
    assert_eq!(
        p,
        Path::new("/sys/fs/cgroup/user.slice/app.slice/app-x@1.service")
    );
    assert_eq!(group_dir("1:name=systemd:/x\n"), None);
}

#[test]
fn the_figures_are_names_and_numbers() {
    let f = figures();
    let l: Vec<(&str, f64)> = f
        .split(' ')
        .map(|w| {
            let (name, n) = w.split_once('=').expect(w);
            (name, n.parse().expect(w))
        })
        .collect();
    // a kernel without cgroup v2 or huge pages says less
    assert!(l.len() >= 6, "{f}");
    for name in ["own", "swap", "pss", "free", "took"] {
        assert_eq!(l.iter().filter(|x| x.0 == name).count(), 1, "{name}: {f}");
    }
    assert!(l.iter().any(|x| x.0 == "free" && x.1 > 0.0), "{f}");
    let p = program();
    assert_eq!(p.split(' ').filter(|w| w.contains('=')).count(), 4, "{p}");
    assert!(!p.contains("exe=0 "), "{p}");
}
