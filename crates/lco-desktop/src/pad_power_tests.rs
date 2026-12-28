use super::*;

#[test]
fn kinds_by_vendor_and_product() {
    for id in ["2006", "2007", "2009", "200e", "2017", "2019", "201e"] {
        assert_eq!(kind("057e", id), Kind::Nintendo, "{id}");
    }
    assert_eq!(kind("057E", "2009"), Kind::Nintendo);
    // a Switch 2 pad speaks another protocol; an unknown Nintendo product is not guessed at
    assert_eq!(kind("057e", "2069"), Kind::LinkOnly);
    assert_eq!(kind("057e", "2073"), Kind::LinkOnly);
    assert_eq!(kind("057e", "0000"), Kind::LinkOnly);
    assert_eq!(kind("054c", "0ce6"), Kind::DualSense);
    assert_eq!(kind("054c", "0df2"), Kind::DualSense);
    // the DualShock 4 has no off command
    assert_eq!(kind("054c", "09cc"), Kind::LinkOnly);
    assert_eq!(kind("045e", "0b13"), Kind::LinkOnly);
    assert_eq!(kind("", ""), Kind::LinkOnly);
    assert_eq!(kind("zz", "0001"), Kind::LinkOnly);
}

#[test]
fn the_nintendo_report_is_subcommand_six_with_a_sleep() {
    let r = nintendo_report(0x13);
    assert_eq!(
        r[..12],
        [
            0x01, 0x03, 0x00, 0x01, 0x40, 0x40, 0x00, 0x01, 0x40, 0x40, 0x06, 0x00
        ]
    );
    // padded with zeroes to the length Steam writes (the report's declared size over Bluetooth)
    assert_eq!(r.len(), 49);
    assert!(r[12..].iter().all(|b| *b == 0));
    assert_eq!(nintendo_report(0)[1], 0);
}

#[test]
fn the_dualsense_report_carries_the_crc_dualsensectl_computes() {
    let r = dualsense_report();
    assert_eq!(r.len(), 47);
    assert_eq!((r[0], r[1]), (0x08, 0x02));
    assert!(r[2..43].iter().all(|b| *b == 0));
    // zlib.crc32(bytes([0x53, 0x08, 0x02] + [0] * 41)) == 0x74e22fd1
    assert_eq!(&r[43..], &0x74e2_2fd1u32.to_le_bytes());
    // the plain CRC-32 of "123456789" is the check value of the IEEE polynomial
    assert_eq!(!crc32_update(0xffff_ffff, b"123456789"), 0xcbf4_3926);
}

#[test]
fn the_feature_ioctl_number_matches_the_kernel_macro() {
    assert_eq!(hidiocsfeature(47), 0xc02f_4806);
}

#[test]
fn uevent_lines_are_read() {
    let t = "DRIVER=nintendo\nHID_ID=0005:0000057E:00002007\nHID_NAME=Joy-Con (R)\nHID_PHYS=aa:bb\nHID_UNIQ=70:48:f7:00:0e:0d\nMODALIAS=hid:b0005g0001v0000057Ep00002007\n";
    assert_eq!(
        parse_uevent(t),
        Some(HidNode {
            bus: 5,
            vendor: 0x057e,
            product: 0x2007,
            uniq: "70:48:f7:00:0e:0d".into(),
        })
    );
    assert_eq!(parse_uevent("HID_NAME=x\n"), None);
    assert_eq!(parse_uevent("HID_ID=junk\n"), None);
    // a USB pad has an empty UNIQ
    let u = parse_uevent("HID_ID=0003:00003537:00000575\nHID_UNIQ=\n").unwrap();
    assert_eq!((u.bus, u.uniq.as_str()), (3, ""));
}

fn sys(nodes: &[(&str, &str)]) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    for (name, uevent) in nodes {
        let dev = d.path().join(name).join("device");
        fs::create_dir_all(&dev).unwrap();
        fs::write(dev.join("uevent"), uevent).unwrap();
    }
    d
}

#[test]
fn the_node_is_found_by_bus_ids_and_mac() {
    let d = sys(&[
        ("hidraw0", "HID_ID=0003:00003537:00000575\nHID_UNIQ=\n"),
        (
            "hidraw3",
            "HID_ID=0005:0000057E:00002006\nHID_UNIQ=70:48:f7:00:0d:0a\n",
        ),
        (
            "hidraw12",
            "HID_ID=0005:0000057E:00002007\nHID_UNIQ=70:48:f7:00:0e:0d\n",
        ),
        (
            "junk",
            "HID_ID=0005:0000057E:00002007\nHID_UNIQ=70:48:f7:00:0e:0d\n",
        ),
    ]);
    assert_eq!(
        find_hidraw(d.path(), 0x057e, 0x2007, "70:48:F7:00:0E:0D"),
        Some(PathBuf::from("/dev/hidraw12"))
    );
    assert_eq!(
        find_hidraw(d.path(), 0x057e, 0x2006, "70:48:f7:00:0d:0a"),
        Some(PathBuf::from("/dev/hidraw3"))
    );
    // the same ids over USB, or another MAC, are not it
    assert_eq!(find_hidraw(d.path(), 0x3537, 0x0575, ""), None);
    assert_eq!(
        find_hidraw(d.path(), 0x057e, 0x2007, "00:00:00:00:00:00"),
        None
    );
    assert_eq!(
        find_hidraw(Path::new("/nonexistent/x"), 0x057e, 0x2007, "a"),
        None
    );
}

#[test]
fn a_kind_without_a_command_sends_nothing() {
    assert_eq!(
        send(Kind::LinkOnly, Path::new("/nonexistent/hidraw9")),
        Ok(0)
    );
    assert_eq!(command_off("045e", "0b13", "aa:bb:cc:dd:ee:ff"), Ok(None));
    // a Switch 2 pad: no command, and no node is even looked for
    assert_eq!(
        command_off_in(
            Path::new("/nonexistent/x"),
            "057e",
            "2069",
            "aa:bb:cc:dd:ee:ff"
        ),
        Ok(None)
    );
}

#[test]
fn a_failed_send_says_the_step_the_node_and_the_os_error() {
    let e = send(Kind::Nintendo, Path::new("/nonexistent/hidraw9")).unwrap_err();
    assert!(e.starts_with("open /nonexistent/hidraw9 failed: "), "{e}");
    assert!(e.contains("No such file"), "{e}");
    let e = send(Kind::DualSense, Path::new("/nonexistent/hidraw9")).unwrap_err();
    assert!(e.starts_with("open /nonexistent/hidraw9 failed: "), "{e}");
    // a node that opens but takes no write: /dev/full
    let e = send(Kind::Nintendo, Path::new("/dev/full")).unwrap_err();
    assert!(e.starts_with("write to /dev/full failed: "), "{e}");
    // an ioctl on something that is no hidraw node
    let e = send(Kind::DualSense, Path::new("/dev/null")).unwrap_err();
    assert!(
        e.starts_with("ioctl HIDIOCSFEATURE on /dev/null failed: "),
        "{e}"
    );
    // no node for the pad at all
    let d = sys(&[]);
    let e = command_off_in(d.path(), "057e", "2007", "aa:bb:cc:dd:ee:ff").unwrap_err();
    assert_eq!(e, "no hidraw node found for 057e:2007 at aa:bb:cc:dd:ee:ff");
}

#[test]
fn the_nintendo_bytes_are_what_is_written() {
    let d = tempfile::tempdir().unwrap();
    let node = d.path().join("hidraw7");
    fs::write(&node, b"").unwrap();
    assert_eq!(send(Kind::Nintendo, &node), Ok(49));
    assert_eq!(fs::read(&node).unwrap(), nintendo_report(0));
}

#[test]
fn the_wait_ends_at_once_when_the_node_is_already_gone() {
    let mut slept = Vec::new();
    let got = wait_gone(
        &mut || false,
        &mut |d| slept.push(d),
        GONE_WITHIN,
        GONE_EVERY,
    );
    assert_eq!(got, Some(Duration::ZERO));
    assert!(slept.is_empty());
}

#[test]
fn the_wait_ends_when_the_node_goes_after_some_looks() {
    let mut looks = 0;
    let mut slept = Duration::ZERO;
    let got = wait_gone(
        &mut || {
            looks += 1;
            looks <= 4
        },
        &mut |d| slept += d,
        GONE_WITHIN,
        GONE_EVERY,
    );
    assert_eq!(got, Some(Duration::from_millis(200)));
    assert_eq!(slept, Duration::from_millis(200));
    assert_eq!(looks, 5);
}

#[test]
fn the_wait_gives_up_at_the_limit_when_the_node_stays() {
    let mut looks = 0;
    let mut slept = Duration::ZERO;
    let got = wait_gone(
        &mut || {
            looks += 1;
            true
        },
        &mut |d| slept += d,
        GONE_WITHIN,
        GONE_EVERY,
    );
    assert_eq!(got, None);
    assert_eq!(slept, GONE_WITHIN);
    // looked at 0, 50, ... 1500 ms
    assert_eq!(looks, 31);
    // it went on the very last look (at the limit): still counts
    let mut n = 0;
    let got = wait_gone(
        &mut || {
            n += 1;
            n <= 30
        },
        &mut |_| {},
        GONE_WITHIN,
        GONE_EVERY,
    );
    assert_eq!(got, Some(GONE_WITHIN));
}

fn attempt(outcome: Outcome) -> Attempt {
    Attempt {
        name: "Joy-Con (R)".into(),
        ids: "057e:2007".into(),
        mac: "70:48:F7:00:00:02".into(),
        node: Some(PathBuf::from("/dev/hidraw7")),
        kind: Kind::Nintendo,
        sent: 49,
        outcome,
    }
}

#[test]
fn the_log_line_tells_the_outcomes_apart() {
    let when = "2026-12-11 14:03:07";
    let went = log_line(when, &attempt(Outcome::Went(120)));
    assert_eq!(
        went,
        "2026-12-11 14:03:07\tJoy-Con (R)\t057e:2007\t70:48:F7:00:00:02\t/dev/hidraw7\tNintendo\t49 bytes\tpad went away by itself after 120 ms (no BlueZ call)"
    );
    let stayed = log_line(
        when,
        &attempt(Outcome::Stayed(
            1500,
            Err("BlueZ does not know that controller".into()),
        )),
    );
    assert!(
        stayed.contains("still there after 1500 ms, its command was ignored"),
        "{stayed}"
    );
    assert!(
        stayed.ends_with("BlueZ disconnect: BlueZ does not know that controller"),
        "{stayed}"
    );
    let mut a = attempt(Outcome::Failed(
        "open /dev/hidraw7 failed: Permission denied".into(),
        Ok(()),
    ));
    a.sent = 0;
    a.node = None;
    let failed = log_line(when, &a);
    assert!(failed.contains("\tno node\t"), "{failed}");
    assert!(failed.contains("\t0 bytes\t"), "{failed}");
    assert!(
        failed.ends_with(
            "command failed: open /dev/hidraw7 failed: Permission denied; BlueZ disconnect ok"
        ),
        "{failed}"
    );
    let link = log_line(when, &attempt(Outcome::LinkOnly(Ok(()))));
    assert!(link.ends_with("link only; BlueZ disconnect ok"), "{link}");
    // one line, whatever the pad calls itself
    let mut a = attempt(Outcome::Went(1));
    a.name = "Evil\nName".into();
    assert_eq!(log_line(when, &a).lines().count(), 1);
}

#[test]
fn the_log_is_appended_and_kept_small() {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("sub").join("pad-power.log");
    append_log(&file, "one").unwrap();
    append_log(&file, "two").unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "one\ntwo\n");
    // past the limit the newest half stays, from a line start
    let line = "x".repeat(99);
    let mut text = String::new();
    for i in 0..700 {
        text.push_str(&format!("{i:04}{line}\n"));
    }
    assert!(text.len() > LOG_LIMIT);
    fs::write(&file, &text).unwrap();
    append_log(&file, "last").unwrap();
    let kept = fs::read_to_string(&file).unwrap();
    assert!(kept.len() <= text.len() / 2 + 200, "{}", kept.len());
    assert!(
        kept.starts_with("03"),
        "starts at a whole line: {}",
        &kept[..8]
    );
    assert!(kept.ends_with("last\n"));
    assert!(kept.lines().all(|l| l == "last" || l.len() == 103));
}

#[test]
fn only_an_unknown_or_unconnected_pad_is_no_news_for_bluez() {
    assert!(bluez_benign("BlueZ does not know that controller"));
    assert!(bluez_benign("org.bluez.Error.NotConnected: Not connected"));
    assert!(!bluez_benign("org.freedesktop.DBus.Error.NoReply: timeout"));
    assert!(!bluez_benign(
        "org.bluez.Error.Failed: br-connection-canceled"
    ));
}

#[test]
fn the_state_folder_follows_xdg_then_home() {
    let p = |s: &str| Some(PathBuf::from(s));
    assert_eq!(
        state_dir_in(p("/x/state"), p("/home/u")),
        p("/x/state/lutris-console")
    );
    // a relative XDG_STATE_HOME is ignored
    assert_eq!(
        state_dir_in(p("rel"), p("/home/u")),
        p("/home/u/.local/state/lutris-console")
    );
    assert_eq!(
        state_dir_in(None, p("/home/u")),
        p("/home/u/.local/state/lutris-console")
    );
    assert_eq!(state_dir_in(None, None), None);
    assert_eq!(state_dir_in(None, p("")), None);
}
