use super::*;

const FILE: &str = "WINE REGISTRY Version 2\n;; All keys relative to REGISTRY\\\\User\\\\S-1-5-21-0-0-0-1000\n\n#arch=win64\n\n[Software\\\\Valve\\\\Half-Life\\\\Settings] 1700000000\n#time=1da0c5a2b3c4d5e\n\"ScreenWidth\"=dword:00000780\n\"ScreenHeight\"=dword:00000438\n\"Odd \\\"name\\\"=x\"=\"a\\\\b\"\n@=\"plain\"\n\"Long\"=hex:01,02,03,\\\n  04,05,06,\\\n  07\n\n[Software\\\\Wine\\\\Other] 1700000001\n#time=1da0c5a2b3c4d5f\n\"Keep\"=\"me\"\n";

const KEY: &str = "Software\\Valve\\Half-Life\\Settings";

fn one(name: &str, line: &str) -> Value {
    (name.into(), vec![line.into()])
}

#[test]
fn a_key_is_read_with_its_values_as_written() {
    let got = get(FILE, &KEY.to_uppercase(), false);
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].0, KEY);
    let names: Vec<&str> = got[0].1.iter().map(|v| v.0.as_str()).collect();
    assert_eq!(
        names,
        [
            "\"ScreenWidth\"",
            "\"ScreenHeight\"",
            "\"Odd \\\"name\\\"=x\"",
            "@",
            "\"Long\""
        ]
    );
    assert_eq!(got[0].1[4].1.len(), 3, "a long value keeps its lines");
    assert!(get(FILE, "Software\\Valve", false).is_empty());
    assert_eq!(get(FILE, "Software\\Valve", true).len(), 1, "keys under it");
    assert!(
        get(FILE, "Software\\Val", true).is_empty(),
        "no part of a name"
    );
}

#[test]
fn the_same_values_leave_all_but_the_marks_of_time() {
    let keys = get(FILE, KEY, false);
    let new = put(FILE, &keys, false, 1_700_000_000);
    let plain = |t: &str| -> Vec<String> {
        let l = t.split('\n').filter(|l| !l.starts_with("#time="));
        l.map(String::from).collect()
    };
    assert_eq!(plain(&new), plain(FILE));
    assert_eq!(new.len(), FILE.len());
    assert_eq!(put(FILE, &keys, true, 1_700_000_000), new);
}

#[test]
fn a_value_is_changed_where_it_stands_and_a_new_one_comes_last() {
    let keys = vec![(
        KEY.to_lowercase(),
        vec![
            one("\"screenwidth\"", "\"screenwidth\"=dword:00000a00"),
            one("\"New\"", "\"New\"=\"1\""),
        ],
    )];
    let new = put(FILE, &keys, false, 1_800_000_000);
    let want = "[Software\\\\Valve\\\\Half-Life\\\\Settings] 1800000000\n#time=1dda4c66b338000\n\"screenwidth\"=dword:00000a00\n\"ScreenHeight\"=dword:00000438\n\"Odd \\\"name\\\"=x\"=\"a\\\\b\"\n@=\"plain\"\n\"Long\"=hex:01,02,03,\\\n  04,05,06,\\\n  07\n\"New\"=\"1\"\n\n[Software\\\\Wine\\\\Other] 1700000001\n#time=1da0c5a2b3c4d5f\n\"Keep\"=\"me\"\n";
    assert!(new.ends_with(want), "{new}");
    assert!(new.starts_with("WINE REGISTRY Version 2\n;; All keys"));
    assert!(holds(&new, &keys));
    assert!(!holds(FILE, &keys));
    // the hex is the same instant in 100 ns since 1601
    assert_eq!(
        u64::from_str_radix("1dda4c66b338000", 16).unwrap(),
        (1_800_000_000 + 11_644_473_600) * 10_000_000
    );
}

#[test]
fn replacing_drops_what_the_keys_do_not_name() {
    let keys = vec![(KEY.to_string(), vec![one("@", "@=\"other\"")])];
    let new = put(FILE, &keys, true, 1_800_000_000);
    let got = get(&new, KEY, false);
    assert_eq!(got[0].1, vec![one("@", "@=\"other\"")]);
    assert_eq!(get(&new, "Software\\Wine\\Other", false)[0].1.len(), 1);
}

#[test]
fn a_key_that_is_not_there_gets_a_section_at_the_end() {
    let keys = vec![(
        "Software\\New Co\\Game".to_string(),
        vec![one("\"Quality\"", "\"Quality\"=dword:00000002")],
    )];
    for text in [
        FILE.to_string(),
        format!("{FILE}\n\n"),
        FILE.trim_end().to_string(),
    ] {
        let new = put(&text, &keys, false, 1_800_000_000);
        let want = "\"Keep\"=\"me\"\n\n[Software\\\\New Co\\\\Game] 1800000000\n#time=1dda4c66b338000\n\"Quality\"=dword:00000002\n";
        assert!(new.ends_with(want), "{new:?}");
        assert!(holds(&new, &keys));
        // and once more changes nothing but nothing
        assert_eq!(put(&new, &keys, false, 1_800_000_000), new);
    }
}

#[test]
fn keys_are_kept_as_a_text_and_read_back() {
    let keys = get(FILE, "Software", true);
    assert_eq!(keys.len(), 2);
    let text = dump(&keys);
    assert!(text.starts_with("; lutris-console registry preset 1\n\n[Software\\\\Valve\\\\Half-Life\\\\Settings]\n\"ScreenWidth\""));
    assert_eq!(load(&text), keys);
    assert!(holds(FILE, &keys));
    assert!(load("").is_empty());
}

#[test]
fn a_key_that_is_gone_holds_nothing() {
    let keys = vec![("Software\\Gone".to_string(), vec![one("@", "@=\"x\"")])];
    assert!(!holds(FILE, &keys));
    assert!(holds(FILE, &vec![("Software\\Gone".to_string(), vec![])]));
}

#[test]
fn bytes_that_are_no_ascii_come_back_as_they_were() {
    let all: Vec<u8> = (0..=255).collect();
    assert_eq!(bytes_of(&text_of(&all)), all);
    let file = [FILE.as_bytes(), b"\"Name\"=\"\xe9\xff\x80\"\n"].concat();
    let keys = vec![(KEY.to_string(), vec![one("@", "@=\"z\"")])];
    let new = bytes_of(&put(&text_of(&file), &keys, false, 1_800_000_000));
    assert!(new.ends_with(b"\"Name\"=\"\xe9\xff\x80\"\n"));
}

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("lco-reg-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("a folder");
    d
}

#[test]
fn only_a_wine_server_of_this_prefix_makes_it_busy() {
    let d = scratch("busy");
    let prefix = d.join("pfx");
    std::fs::create_dir_all(&prefix).unwrap();
    let proc = d.join("proc");
    let one = |pid: &str, comm: &str, env: &[u8]| {
        std::fs::create_dir_all(proc.join(pid)).unwrap();
        std::fs::write(proc.join(pid).join("comm"), comm).unwrap();
        std::fs::write(proc.join(pid).join("environ"), env).unwrap();
    };
    let mine = format!("A=1\0WINEPREFIX={}/../pfx\0B=2\0", prefix.display());
    one("30", "wineserver\n", mine.as_bytes());
    one("10", "wineserver64\n", mine.as_bytes());
    one("11", "fish\n", mine.as_bytes());
    one("12", "wineserver\n", b"WINEPREFIX=/somewhere/else\0");
    one("13", "wineserver\n", b"NOWINEPREFIX=1\0");
    one("self", "wineserver\n", mine.as_bytes());
    assert_eq!(busy_in(&proc, &prefix), [10, 30]);
    assert!(busy_in(&proc, &d.join("other")).is_empty());
    assert!(busy_in(&d.join("no-proc"), &prefix).is_empty());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_write_keeps_the_first_file_and_its_rights() {
    use std::os::unix::fs::PermissionsExt;
    let d = scratch("write");
    let f = d.join("user.reg");
    std::fs::write(&f, FILE).unwrap();
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o640)).unwrap();
    let keys = vec![(KEY.to_string(), vec![one("@", "@=\"first\"")])];
    write(&f, &keys, false, 1_800_000_000).unwrap();
    let second = vec![(KEY.to_string(), vec![one("@", "@=\"second\"")])];
    write(&f, &second, false, 1_800_000_001).unwrap();
    let now = std::fs::read_to_string(&f).unwrap();
    assert!(holds(&now, &second));
    assert_eq!(
        std::fs::read_to_string(d.join("user.reg.lco-bak")).unwrap(),
        FILE
    );
    assert_eq!(
        std::fs::metadata(&f).unwrap().permissions().mode() & 0o777,
        0o640
    );
    assert!(!d.join("user.reg.lco-tmp").exists());
    // what is there already is not written again
    let before = std::fs::metadata(&f).unwrap().modified().unwrap();
    write(&f, &second, false, 1_800_000_001).unwrap();
    assert_eq!(std::fs::metadata(&f).unwrap().modified().unwrap(), before);
    assert!(write(&d.join("none.reg"), &keys, false, 1).is_err());
    let _ = std::fs::remove_dir_all(&d);
}

/// Every key of real registry files comes back as it was. Asked by hand:
/// `LCO_REAL_REG=/a/user.reg:/b/user.reg cargo test -p lco-media real_registry -- --ignored`
#[test]
#[ignore]
fn real_registry_files_are_rebuilt_as_they_were() {
    let files = std::env::var("LCO_REAL_REG").expect("LCO_REAL_REG");
    let (mut keys, mut bad) = (0, vec![]);
    for f in files.split(':').filter(|f| !f.is_empty()) {
        let was = std::fs::read(f).expect("the file");
        let text = text_of(&was);
        assert_eq!(bytes_of(&text), was);
        let lines = lines_of(&text);
        let all = sections(&lines);
        // each key by itself is too slow for the big files: all of a file at once, each at its own time
        let mut new = lines.clone();
        for (key, a, b) in &all {
            let (marks, values, tail) = split(&lines[a + 1..*b]);
            let mut block = vec![lines[*a].clone()];
            block.extend(marks);
            block.extend(
                merged(values.clone(), &values, false)
                    .into_iter()
                    .flat_map(|v| v.1),
            );
            block.extend(tail);
            if block != lines[*a..*b] {
                bad.push(format!("{f}: {key}"));
            }
            new.splice(*a..*b, block);
            keys += 1;
        }
        assert_eq!(bytes_of(&new.join("\n")), was, "{f}");
    }
    println!("{keys} keys");
    assert!(bad.is_empty(), "{bad:?}");
}
