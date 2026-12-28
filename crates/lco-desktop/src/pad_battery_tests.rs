//! Tests of the batteries: a made-up `/sys`, and the tracker with the time as a number.
use super::*;
use std::os::unix::fs::symlink;

const PAD: &str = "7fdb000000000000 0 0 0 0";
const S: Duration = Duration::from_secs(1);

struct Sys(tempfile::TempDir);

impl Sys {
    fn new() -> Sys {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("class/input")).unwrap();
        Sys(d)
    }
    fn put(&self, file: &str, t: &str) {
        let p = self.0.path().join(file);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, t).unwrap();
    }
    /// An input device at `devices/<at>` whose node is `event<n>`.
    fn input(&self, n: u32, at: &str, [bus, ven, pro]: [&str; 3], uniq: &str, name: &str) {
        let dir = format!("devices/{at}");
        for (f, t) in [
            ("id/bustype", bus),
            ("id/vendor", ven),
            ("id/product", pro),
            ("uniq", uniq),
            ("phys", if uniq.is_empty() { "usb-1/input0" } else { "" }),
            ("name", name),
            ("capabilities/key", PAD),
        ] {
            self.put(&format!("{dir}/{f}"), &format!("{t}\n"));
        }
        let ev = self.0.path().join(format!("class/input/event{n}"));
        std::fs::create_dir_all(&ev).unwrap();
        symlink(self.0.path().join(&dir), ev.join("device")).unwrap();
    }
    fn supply(&self, dev: &str, capacity: &str, status: &str) {
        self.put(
            &format!("devices/{dev}/power_supply/b/capacity"),
            &format!("{capacity}\n"),
        );
        self.put(
            &format!("devices/{dev}/power_supply/b/status"),
            &format!("{status}\n"),
        );
    }
    fn look(&self) -> Vec<PadSeen> {
        find(self.0.path()).into_iter().map(|f| f.seen).collect()
    }
}

const BT: &str = "virtual/misc/uhid/0005:054C:0CE6.0035";
const DS: [&str; 3] = ["0005", "054c", "0ce6"];
const MAC: &str = "24:a6:fa:00:00:01";

#[test]
fn a_bluetooth_pad_has_the_battery_of_its_own_device() {
    let s = Sys::new();
    s.input(
        25,
        &format!("{BT}/input/input348"),
        DS,
        MAC,
        "DualSense Wireless Controller",
    );
    s.supply(BT, "95", "Discharging");
    assert_eq!(
        s.look(),
        [PadSeen {
            key: format!("054c:0ce6@{MAC}"),
            node: "/dev/input/event25".into(),
            name: "DualSense".into(),
            battery: Some(Battery::at(95)),
            model: "dualsense".into(),
            last: false,
        }]
    );
}

#[test]
fn the_pads_programs_make_are_not_there() {
    let s = Sys::new();
    // InputPlumber's DualSense: uhid as USB, with a battery that always says 100 %
    let v = "virtual/misc/uhid/0003:054C:0CE6.0037";
    s.input(
        30,
        &format!("{v}/input/input359"),
        ["0003", "054c", "0ce6"],
        "d2:b7:5c:00:00:02",
        "Sony Interactive Entertainment DualSense Wireless Controller",
    );
    s.supply(v, "100", "Full");
    // Steam's and InputPlumber's Xbox pads: uinput
    s.input(
        31,
        "virtual/input/input9",
        ["0003", "045e", "028e"],
        "",
        "Microsoft X-Box 360 pad 0",
    );
    // the DualSense with a sound card on the virtual USB port, 2026-12-24: "connected, battery low, 5 %" for no pad
    let u = "platform/vhci_hcd.0/usb12/12-1/12-1:1.3/0003:054C:0CE6.004E";
    s.input(
        32,
        &format!("{u}/input/input554"),
        ["0003", "054c", "0ce6"],
        "24:a6:fa:00:00:02",
        "Sony Interactive Entertainment DualSense Wireless Controller",
    );
    s.supply(u, "5", "Discharging");
    assert_eq!(s.look(), []);
}

#[test]
fn a_device_without_a_pads_buttons_is_no_pad() {
    let s = Sys::new();
    s.input(3, "pci/usb1/1-1/1-1:1.0/input/input3", DS, "", "Keyboard");
    s.put(
        "devices/pci/usb1/1-1/1-1:1.0/input/input3/capabilities/key",
        "1f0000 0 0 0 0\n",
    );
    assert_eq!(s.look(), []);
}

#[test]
fn a_battery_that_was_not_reported_yet_is_not_known() {
    let s = Sys::new();
    s.input(25, &format!("{BT}/input/input1"), DS, MAC, "DualSense");
    s.supply(BT, "100", "Unknown");
    assert_eq!(s.look()[0].battery, None);
    s.supply(BT, "35", "Charging");
    let b = s.look()[0].battery.unwrap();
    assert!(b.charging && b.percent == Some(35));
}

#[test]
fn a_pad_that_gives_only_a_word_has_its_word() {
    let s = Sys::new();
    s.input(
        7,
        "pci/usb1/1-1/1-1:1.0/gip/input/input7",
        ["0003", "045e", "0b12"],
        "",
        "Xbox Controller",
    );
    let at = "devices/pci/usb1/1-1/1-1:1.0/gip/power_supply/b";
    s.put(&format!("{at}/status"), "Discharging\n");
    s.put(&format!("{at}/capacity_level"), "Low\n");
    let b = s.look()[0].battery.unwrap();
    assert_eq!((b.number(), b.bars(), b.text()), (-1, 1, "Low".into()));
    assert!(b.low());
}

#[test]
fn the_battery_of_another_usb_device_is_not_taken() {
    let s = Sys::new();
    s.input(24, "usb1/1-1/input/input83", DS, "", "Pad");
    s.put("devices/usb1/1-1/idVendor", "3537\n");
    // a device beside it on the same hub
    s.supply("usb1", "50", "Discharging");
    assert_eq!(s.look()[0].battery, None);
}

#[test]
fn two_of_the_same_pad_have_two_keys() {
    let s = Sys::new();
    for n in [10, 9] {
        s.input(
            n,
            &format!("pci/usb{n}/i/input/input{n}"),
            ["0003", "3537", "1098"],
            "",
            "Pad",
        );
    }
    let l = s.look();
    // in the order of the numbers, as InputPlumber's state has them
    assert_eq!(l[0].node, "/dev/input/event9");
    assert_eq!(l[0].key, "3537:1098@usb-1/input0");
    assert_eq!(l[1].key, "3537:1098@usb-1/input0#2");
}

#[test]
fn the_vendor_channel_of_the_dongle_is_found_by_its_descriptor() {
    let s = Sys::new();
    let usb = "devices/pci/usb8/8-5";
    s.input(
        61,
        "pci/usb8/8-5/8-5:1.0/input/input61",
        ["0003", "3537", "1098"],
        "",
        "GameSir",
    );
    s.put(&format!("{usb}/idVendor"), "3537\n");
    for (i, d, n) in [("1", "\u{5}\u{1}\u{9}\u{6}", 12), ("2", "", 13)] {
        let hid = format!("{usb}/8-5:1.{i}/0003:3537:1098.00{i}");
        s.put(&format!("{hid}/report_descriptor"), d);
        s.put(&format!("{hid}/hidraw/hidraw{n}/uevent"), "");
    }
    let real = find(s.0.path())[0].real.clone();
    assert_eq!(vendor_channel(&real), None);
    let desc = format!("{usb}/8-5:1.2/0003:3537:1098.002/report_descriptor");
    std::fs::write(s.0.path().join(desc), [0x06, 0x7a, 0xff, 0x09, 0x01]).unwrap();
    assert_eq!(vendor_channel(&real).as_deref(), Some("hidraw13"));
}

#[test]
fn a_gamesir_answer_is_read_and_anything_else_is_not() {
    // as the dongle answered on 2026-12-24 (80 %)
    let mut r = [0u8; 64];
    r[..19].copy_from_slice(&[
        0x01, 0x25, 0xf3, 0x20, 0xa1, 0x64, 0x01, 0, 0, 0, 0x28, 0, 0, 0, 0, 0, 0x04, 0x02, 0x50,
    ]);
    assert_eq!(parse_gamesir(&r), Some(Battery::at(80)));
    r[18] = 0xff;
    let b = parse_gamesir(&r).unwrap();
    assert_eq!((b.text(), b.bars()), ("Charging".into(), -1));
    r[18] = 180;
    assert_eq!(parse_gamesir(&r), None);
    r[18] = 80;
    r[16] = 0;
    assert_eq!(parse_gamesir(&r), None);
    assert_eq!(parse_gamesir(&r[..10]), None);
}

#[test]
fn the_scanner_looks_when_a_node_comes_and_else_now_and_then() {
    let s = Sys::new();
    let mut c = Scanner::at(s.0.path(), "/nowhere");
    assert_eq!(c.look(S * 100), Some(vec![]));
    assert_eq!(c.look(S * 101), None);
    s.input(25, &format!("{BT}/input/input1"), DS, MAC, "DualSense");
    s.supply(BT, "100", "Unknown");
    assert_eq!(c.look(S * 102).unwrap()[0].battery, None);
    // not known yet: looked at again at once, but not for ever
    s.supply(BT, "85", "Discharging");
    assert_eq!(c.look(S * 103).unwrap()[0].battery, Some(Battery::at(85)));
    assert_eq!(c.look(S * 104), None);
    assert!(c.look(S * 113).is_some());
}

#[test]
fn the_words_and_the_bars() {
    let t = |p, c| {
        let mut b = Battery::at(p);
        b.charging = c;
        b
    };
    assert_eq!(t(95, false).text(), "95 %");
    assert_eq!(t(40, true).text(), "Charging, 40 %");
    assert_eq!(t(40, true).short(), "40 %");
    let bars: Vec<i32> = [9, 10, 39, 40, 74, 75, 100]
        .iter()
        .map(|p| t(*p, false).bars())
        .collect();
    assert_eq!(bars, [0, 1, 1, 2, 2, 3, 3]);
    assert!(t(15, false).low() && !t(16, false).low() && !t(5, true).low());
}

fn pad(key: &str, battery: Option<Battery>) -> PadSeen {
    PadSeen {
        key: key.into(),
        node: String::new(),
        name: key.to_uppercase(),
        battery,
        model: "xbox".into(),
        last: false,
    }
}

fn on(p: u8) -> Option<Battery> {
    Some(Battery::at(p))
}

const NO: &dyn Fn(&str) -> bool = &|_| false;

/// A tracker past its quiet start, with `seen` there from the start.
fn started(seen: &[PadSeen]) -> Tracker {
    let mut t = Tracker::default();
    assert_eq!(t.observe(seen, S, NO), []);
    assert_eq!(t.observe(seen, S * 9, NO), []);
    t
}

#[test]
fn a_pad_that_comes_is_told_once_with_its_battery() {
    let mut t = started(&[]);
    // the first report is not in yet
    assert_eq!(t.observe(&[pad("a", None)], S * 10, NO), []);
    assert_eq!(
        t.observe(&[pad("a", on(95))], S * 11, NO),
        [Event::Connected("A".into(), on(95))]
    );
    assert_eq!(t.observe(&[pad("a", on(95))], S * 12, NO), []);
}

#[test]
fn a_pad_without_a_battery_is_told_after_a_moment() {
    let mut t = started(&[]);
    let p = [pad("a", None)];
    assert_eq!(t.observe(&p, S * 10, NO), []);
    assert_eq!(t.observe(&p, S * 12, NO), []);
    assert_eq!(
        t.observe(&p, S * 13, NO),
        [Event::Connected("A".into(), None)]
    );
}

#[test]
fn a_pad_that_is_made_again_is_no_news() {
    let p = [pad("a", on(50))];
    let mut t = started(&p);
    assert_eq!(t.observe(&[], S * 10, NO), []);
    assert_eq!(t.observe(&[], S * 12, NO), []);
    assert_eq!(t.observe(&p, S * 12, NO), []);
    assert_eq!(t.observe(&p, S * 60, NO), []);
}

#[test]
fn a_pad_that_goes_is_told_after_the_grace_and_once() {
    let mut t = started(&[pad("a", on(50))]);
    assert_eq!(t.observe(&[], S * 10, NO), []);
    assert_eq!(
        t.observe(&[], S * 13, NO),
        [Event::Disconnected("A".into())]
    );
    assert_eq!(t.observe(&[], S * 14, NO), []);
}

#[test]
fn a_pad_the_player_turned_off_is_no_news_when_it_goes_but_is_when_it_comes_back() {
    let p = [pad("a", on(50))];
    let mut t = started(&p);
    let off: &dyn Fn(&str) -> bool = &|k| k == "a";
    assert_eq!(t.observe(&[], S * 10, off), []);
    assert_eq!(t.observe(&[], S * 13, off), []);
    assert_eq!(t.observe(&p, S * 20, off).len(), 1);
}

#[test]
fn a_pad_that_was_there_only_for_a_blink_is_never_told() {
    let mut t = started(&[]);
    assert_eq!(t.observe(&[pad("a", None)], S * 10, NO), []);
    assert_eq!(t.observe(&[], S * 11, NO), []);
    assert_eq!(t.observe(&[], S * 20, NO), []);
}

#[test]
fn a_low_battery_is_told_once_until_it_was_charged() {
    let mut t = started(&[pad("a", on(25))]);
    let mut at = |p: Option<Battery>, s: u32| t.observe(&[pad("a", p)], S * s, NO);
    assert_eq!(at(on(15), 10), [Event::Low("A".into(), Battery::at(15))]);
    assert_eq!(at(on(5), 11), []);
    // a reading that jumps a little is no new warning
    assert_eq!(at(on(16), 12), []);
    assert_eq!(at(on(15), 13), []);
    let mut c = Battery::at(15);
    c.charging = true;
    assert_eq!(at(Some(c), 14), []);
    assert_eq!(at(on(15), 15).len(), 1);
}

#[test]
fn a_battery_that_is_low_at_the_start_is_told_after_the_quiet() {
    let mut t = Tracker::default();
    let p = [pad("a", on(5))];
    assert_eq!(t.observe(&p, S, NO), []);
    assert_eq!(
        t.observe(&p, S * 6, NO),
        [Event::Low("A".into(), Battery::at(5))]
    );
}

#[test]
fn a_pad_that_comes_low_has_one_notice() {
    let mut t = started(&[]);
    let p = [pad("a", on(15))];
    let e = t.observe(&p, S * 10, NO);
    assert_eq!(
        say(&e),
        [Said {
            text: "A connected \u{b7} battery low, 15 %".into(),
            warn: true,
            battery: on(15),
        }]
    );
    assert_eq!(t.observe(&p, S * 11, NO), []);
}

#[test]
fn what_happens_together_is_said_together() {
    let c = |n: &str, b| Event::Connected(n.into(), b);
    let texts = |e: &[Event]| -> Vec<String> { say(e).into_iter().map(|s| s.text).collect() };
    assert_eq!(texts(&[c("A", on(95))]), ["A connected \u{b7} 95 %"]);
    assert_eq!(texts(&[c("A", None)]), ["A connected"]);
    assert_eq!(
        texts(&[c("A", on(95)), c("B", None)]),
        ["A and B connected"]
    );
    let d = |n: &str| Event::Disconnected(n.into());
    assert_eq!(
        texts(&[d("A"), d("B"), d("C")]),
        ["3 controllers disconnected"]
    );
    assert_eq!(
        texts(&[c("A", on(5)), c("B", on(80)), d("C")]),
        [
            "C disconnected",
            "A and B connected",
            "A battery low \u{b7} 5 %"
        ]
    );
}

#[test]
fn the_pad_in_use_is_the_last_one_else_the_first_with_a_battery() {
    let l = [pad("b", None), pad("a", on(40)), pad("c", on(70))];
    let of = |l: &[PadSeen], last| pad_in_use(l, last).map(|p| (p.key.clone(), p.battery));
    let is = |k: &str, b| Some((k.to_owned(), b));
    assert_eq!(of(&l, None), is("a", on(40)));
    // the pad in use has no battery: nothing is shown for another one
    assert_eq!(of(&l, Some("b")), is("b", None));
    assert_eq!(of(&l, Some("gone")), is("a", on(40)));
    // none is known at all: the first pad, for its picture
    assert_eq!(of(&l[..1], None), is("b", None));
    assert_eq!(of(&[], Some("a")), None);
}

#[test]
fn the_overlay_is_told_which_pad_was_last() {
    // it opens before it saw a press: the pad the console marked is the one, though it has no battery
    let l = marked(vec![pad("a", on(40)), pad("b", None)], Some("b"));
    assert_eq!(pad_in_use(&l, None).map(|p| p.key.as_str()), Some("b"));
    assert_eq!(pad_in_use(&l, Some("a")).map(|p| p.key.as_str()), Some("a"));
    let json = serde_json::to_string(&l).unwrap();
    assert_eq!(json.matches("\"last\":true").count(), 1);
    assert!(!json.contains("\"last\":false"));
    assert_eq!(serde_json::from_str::<Vec<PadSeen>>(&json).unwrap(), l);
    // another one takes its place, and none when it went away
    let l = marked(l, Some("a"));
    assert_eq!((l[0].last, l[1].last), (true, false));
    assert!(marked(l, None).iter().all(|p| !p.last));
}

#[test]
fn given_names_are_used() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("c.json");
    std::fs::write(&f, r#"{"pads":{"a":{"name":" Red one "},"b":{"name":""}}}"#).unwrap();
    let mut l = [pad("a", None), pad("b", None)];
    use_given_names(&mut l, &Saved::load_from(&f));
    assert_eq!((l[0].name.as_str(), l[1].name.as_str()), ("Red one", "B"));
}

#[test]
fn the_test_list_is_read() {
    let l = parse_fake("1209:0001@fake0=95, 1209:0001@fake1=15+,bad,x=y");
    assert_eq!(l.len(), 2);
    assert_eq!(l[0].battery, on(95));
    assert!(l[1].battery.unwrap().charging);
}

#[test]
fn the_list_for_the_overlay_reads_back() {
    let l = vec![pad("a", on(40)), pad("b", None)];
    let back: Vec<PadSeen> = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    assert_eq!(back, l);
}

#[test]
fn after_a_sleep_the_pads_that_went_and_come_back_are_no_news() {
    let p = [pad("a", on(50)), pad("b", on(60))];
    let mut t = started(&p);
    let no = |_: &str| false;
    // asleep at 100 s; the Bluetooth pad "a" is gone when it wakes, "b" takes 5 s to come back
    t.woke(S * 100);
    for i in 100..105 {
        assert!(t.observe(&[], S * i, &no).is_empty());
    }
    for i in 105..120 {
        assert!(t.observe(&p[1..], S * i, &no).is_empty());
    }
    // from then on everything is news again
    let got: Vec<Event> = (120..125).flat_map(|i| t.observe(&p, S * i, &no)).collect();
    assert_eq!(got, [Event::Connected("A".into(), on(50))]);
}

#[test]
fn a_pad_turned_off_is_known_to_the_other_process_for_a_moment() {
    let d = tempfile::tempdir().unwrap();
    let at = || TurnedOff(d.path().join("pads-off.json"));
    assert!(!at().has("a", 1_000_000));
    at().add("a", 1_000_000);
    at().add("b", 1_010_000);
    assert!(at().has("a", 1_014_999) && at().has("b", 1_014_999));
    assert!(!at().has("a", 1_015_000) && at().has("b", 1_015_000));
    // an old one is not kept
    at().add("c", 1_020_000);
    assert_eq!(at().list(1_020_000).len(), 2);
}
