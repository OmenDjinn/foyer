//! `System`'s facts from a made-up sysfs. SPDX-License-Identifier: GPL-3.0-only
use super::*;

fn put(root: &Path, at: &str, what: &str) {
    let p = root.join(at);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, what).unwrap();
}

fn net(root: &Path, name: &str, wifi: bool, link: bool) {
    let at = format!("sys/class/net/{name}");
    put(root, &format!("{at}/device/x"), "");
    put(
        root,
        &format!("{at}/carrier"),
        if link { "1\n" } else { "0\n" },
    );
    if wifi {
        put(root, &format!("{at}/wireless/x"), "");
    }
}

#[test]
fn nothing_there_is_nothing_said() {
    let d = tempfile::tempdir().unwrap();
    let m = read_at(d.path(), || None);
    assert_eq!((m.battery_pct, m.charging, m.net_kind), (-1, false, ""));
    assert!(m.net_ok());
}

#[test]
fn the_computers_battery_and_not_a_controllers() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    put(r, "sys/class/power_supply/pad/type", "Battery");
    put(r, "sys/class/power_supply/pad/scope", "Device");
    put(r, "sys/class/power_supply/pad/capacity", "5");
    put(r, "sys/class/power_supply/AC/type", "Mains");
    assert_eq!(read_at(r, || None).battery_pct, -1);
    put(r, "sys/class/power_supply/BAT0/type", "Battery");
    put(r, "sys/class/power_supply/BAT0/capacity", "61\n");
    put(r, "sys/class/power_supply/BAT0/status", "Charging\n");
    let m = read_at(r, || None);
    assert_eq!((m.battery_pct, m.charging), (61, true));
}

#[test]
fn the_way_onto_the_network() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    net(r, "enp1s0", false, false);
    net(r, "wlan0", true, false);
    let m = read_at(r, || None);
    assert_eq!((m.net_kind, m.net_ok()), ("none", false));
    net(r, "wlan0", true, true);
    let m = read_at(r, || Some(54));
    assert_eq!((m.net_kind, m.net_level), ("wifi", 2));
    assert_eq!(read_at(r, || None).net_level, 3);
    // as the kernel lists it (of 70)
    put(
        r,
        "proc/net/wireless",
        "h\nh\n wlan0: 0000   20.  -80.  -256\n",
    );
    assert_eq!(read_at(r, || Some(99)).net_level, 1);
    // both linked: the default route with the lower metric
    net(r, "enp1s0", false, true);
    assert_eq!(read_at(r, || None).net_kind, "cable");
    put(
        r,
        "proc/net/route",
        "Iface Destination Gateway Flags RefCnt Use Metric\n\
         enp1s0 00000000 0100A8C0 0003 0 0 700\n\
         wlan0 00000000 0100A8C0 0003 0 0 600\n",
    );
    assert_eq!(read_at(r, || None).net_kind, "wifi");
}
