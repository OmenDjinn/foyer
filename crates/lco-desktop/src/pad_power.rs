//! Turning a Bluetooth controller off for real: the pad's own power-off command over its
//! hidraw node, per controller kind, and then waiting for the pad to drop the link by itself. Nintendo
//! Switch 1 pads (Joy-Con, Pro Controller, the grip and the retro pads hid-nintendo drives) take
//! subcommand 0x06 "set HCI state" with argument 0 (sleep); the DualSense takes the Bluetooth-control
//! feature report 0x08 with 2 (off) and a CRC32 trailer (what dualsensectl's `power-off` sends). An Xbox
//! pad, a DualShock 4, a Switch 2 pad (another protocol) and anything else have no command here: the link
//! drop is all there is, and the pad turns itself off or not as its firmware decides. USB pads and
//! 2.4 GHz receivers are not here at all: no host off command is known for them (a GameSir G7 Pro
//! dock ignored the standard GIP power-off packet on 2026-12-11, and Steam has none either); only
//! the pad's own Home button, held about 5 s, turns them off.
//!
//! Whether the user may open the hidraw node: for Nintendo pads yes, Steam's udev rules
//! (`60-steam-input.rules`) give the logged-in user an ACL on them, and InputPlumber only hides their
//! evdev node. InputPlumber does hide the hidraw node of the pads it reads over hidraw (DualSense,
//! DualShock 4): for those the open can fail with a permission error, and the pad is then only
//! disconnected. Steam sends a Bluetooth pad no off command of its own (its client only asks for a
//! disconnect by address, read from steamclient.so on 2026-12-11); these are the documented Nintendo and
//! Sony protocol commands. A pad that got the command drops the link itself, and the kernel then removes its node
//! (`/sys/class/hidraw/hidrawN`): [`wait_gone`] watches for that, so the caller knows the command worked
//! (and must not cut the link first, which a pad may take for a lost link and reconnect). Every attempt
//! leaves one line in `pad-power.log` (see [`log_line`]). The pure parts (the bytes, the node lookup under
//! a given sysfs root, the wait, the log line) are tested; the write to the node is the glue.
//! SPDX-License-Identifier: GPL-3.0-only
use std::fs;
use std::io::Write;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Where the kernel lists the hidraw nodes.
pub const SYS_CLASS_HIDRAW: &str = "/sys/class/hidraw";
/// The bus id of Bluetooth in a `HID_ID` line.
const BUS_BLUETOOTH: u16 = 0x0005;
/// Nintendo's vendor id.
const VENDOR_NINTENDO: u16 = 0x057e;
/// Sony's vendor id.
const VENDOR_SONY: u16 = 0x054c;
/// The Switch 1 pads hid-nintendo drives: Joy-Con (L), Joy-Con (R), Pro Controller, the charging grip, the
/// SNES, N64 and Genesis pads. A Switch 2 pad (057e:2069 and kin) speaks another protocol: not here.
const NINTENDO_SWITCH1: [u16; 7] = [0x2006, 0x2007, 0x2009, 0x200e, 0x2017, 0x2019, 0x201e];
/// The DualSense and the DualSense Edge: the two pads that take the feature report.
const DUALSENSE: [u16; 2] = [0x0ce6, 0x0df2];
/// The seed byte of a Sony feature report's CRC (`PS_FEATURE_CRC32_SEED`).
const SONY_FEATURE_SEED: u8 = 0x53;
/// `HIDIOCSFEATURE(len)`: `_IOC(_IOC_READ | _IOC_WRITE, 'H', 0x06, len)`.
const fn hidiocsfeature(len: u64) -> u64 {
    (3 << 30) | (len << 16) | ((b'H' as u64) << 8) | 0x06
}

/// The off command a controller kind takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Switch 1 Joy-Con, Pro Controller and the rest of [`NINTENDO_SWITCH1`]: the 49-byte output report
    /// with subcommand 0x06, argument 0.
    Nintendo,
    /// DualSense and DualSense Edge: the 47-byte feature report 0x08 with 2.
    DualSense,
    /// No off command is known (Xbox, DualShock 4, Switch 2, the rest): the link drop only.
    LinkOnly,
}

/// How a pad was turned off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OffHow {
    /// Its own power-off command reached it and the pad dropped the link by itself: it is off.
    Command,
    /// Only the Bluetooth link was dropped: this kind has no off command (an Xbox or DualShock 4 pad,
    /// a Switch 2 pad, a dongle).
    LinkOnly,
    /// This kind has an off command but it did not work: it could not be sent (no hidraw node, no leave
    /// to open it, a failed write), or it went out and the pad ignored it (still there after the wait).
    /// Only the link was dropped, the pad may stay on. The log (`pad-power.log`) says which.
    CommandFailed,
}

/// The kind of a pad by the vendor and product of its key ("057e", "2007").
pub fn kind(vendor: &str, product: &str) -> Kind {
    let (Some(v), Some(p)) = (hex16(vendor), hex16(product)) else {
        return Kind::LinkOnly;
    };
    if v == VENDOR_NINTENDO && NINTENDO_SWITCH1.contains(&p) {
        Kind::Nintendo
    } else if v == VENDOR_SONY && DUALSENSE.contains(&p) {
        Kind::DualSense
    } else {
        Kind::LinkOnly
    }
}

fn hex16(s: &str) -> Option<u16> {
    u16::from_str_radix(s.trim().trim_start_matches("0x"), 16).ok()
}

/// The length of a Joy-Con's output report 0x01 over Bluetooth, id byte included (its report descriptor
/// declares 48 data bytes). The Switch driver Steam uses (SDL's) was seen writing every subcommand at this
/// length, zero padded; hid-nintendo sends them short. Both reach the pad: this follows SDL.
pub const NINTENDO_LEN: usize = 49;

/// The Nintendo output report: id 0x01, the packet number (0..15), eight neutral rumble bytes, then
/// subcommand 0x06 (set HCI state) with argument 0x00 (disconnect and sleep), zero padded to
/// [`NINTENDO_LEN`]. The other arguments (1, 2, 4) reboot the pad into pairing or reconnecting: never
/// sent.
pub fn nintendo_report(packet: u8) -> [u8; NINTENDO_LEN] {
    let mut r = [0u8; NINTENDO_LEN];
    r[..12].copy_from_slice(&[
        0x01,
        packet & 0x0f,
        0x00,
        0x01,
        0x40,
        0x40,
        0x00,
        0x01,
        0x40,
        0x40,
        0x06,
        0x00,
    ]);
    r
}

/// The DualSense feature report: id 0x08 (Bluetooth control), 2 (off), zeros, then the CRC32 of the
/// seed byte and the first 43 bytes, little-endian, in the last four.
pub fn dualsense_report() -> [u8; 47] {
    let mut r = [0u8; 47];
    r[0] = 0x08;
    r[1] = 0x02;
    let crc = sony_crc(&r[..43]);
    r[43..].copy_from_slice(&crc.to_le_bytes());
    r
}

/// The CRC of a Sony feature report: the plain CRC-32 (IEEE, reflected, 0xFFFFFFFF in and out) of the
/// seed byte followed by `body`.
pub fn sony_crc(body: &[u8]) -> u32 {
    let mut crc = crc32_update(0xffff_ffff, &[SONY_FEATURE_SEED]);
    crc = crc32_update(crc, body);
    !crc
}

fn crc32_update(mut crc: u32, bytes: &[u8]) -> u32 {
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let low = crc & 1;
            crc >>= 1;
            if low == 1 {
                crc ^= 0xedb8_8320;
            }
        }
    }
    crc
}

/// One hidraw node as its `uevent` describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HidNode {
    /// `HID_ID`: the bus (5 is Bluetooth).
    pub bus: u16,
    /// `HID_ID`: the vendor id.
    pub vendor: u16,
    /// `HID_ID`: the product id.
    pub product: u16,
    /// `HID_UNIQ`: the MAC of a Bluetooth device.
    pub uniq: String,
}

/// The `HID_ID=0005:0000057E:00002007` and `HID_UNIQ=` lines of a `device/uevent` file.
pub fn parse_uevent(text: &str) -> Option<HidNode> {
    let mut id = None;
    let mut uniq = String::new();
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("HID_ID=") {
            let mut it = v.split(':').map(|h| u32::from_str_radix(h.trim(), 16).ok());
            let (Some(Some(b)), Some(Some(v)), Some(Some(p))) = (it.next(), it.next(), it.next())
            else {
                return None;
            };
            id = Some((b as u16, v as u16, p as u16));
        } else if let Some(u) = line.strip_prefix("HID_UNIQ=") {
            uniq = u.trim().to_owned();
        }
    }
    let (bus, vendor, product) = id?;
    Some(HidNode {
        bus,
        vendor,
        product,
        uniq,
    })
}

/// The `/dev/hidrawN` of the Bluetooth pad with this vendor, product and MAC, looked for under
/// `sys_class_hidraw` (`/sys/class/hidraw`, or a stand-in in a test).
pub fn find_hidraw(
    sys_class_hidraw: &Path,
    vendor: u16,
    product: u16,
    mac: &str,
) -> Option<PathBuf> {
    let mut names: Vec<_> = fs::read_dir(sys_class_hidraw)
        .ok()?
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("hidraw"))
        .collect();
    names.sort();
    names.into_iter().find_map(|n| {
        let text = fs::read_to_string(sys_class_hidraw.join(&n).join("device/uevent")).ok()?;
        let h = parse_uevent(&text)?;
        (h.bus == BUS_BLUETOOTH
            && h.vendor == vendor
            && h.product == product
            && h.uniq.eq_ignore_ascii_case(mac))
        .then(|| PathBuf::from("/dev").join(n))
    })
}

/// The report bytes of the off command of `kind` as one `(bytes, is_feature_report)`; none for a kind
/// without a command. The one place the bytes are chosen.
fn report_of(kind: Kind) -> Option<(Vec<u8>, bool)> {
    match kind {
        Kind::LinkOnly => None,
        Kind::Nintendo => Some((nintendo_report(0).to_vec(), false)),
        Kind::DualSense => Some((dualsense_report().to_vec(), true)),
    }
}

/// Sends the off command of `kind` to the node and says how many bytes went out. Err(text) when it
/// could not be sent; the text names the step that failed (open, write, ioctl), the node and the OS
/// error, so the log says why. The caller still drops the link.
pub fn send(kind: Kind, node: &Path) -> Result<usize, String> {
    let Some((mut bytes, feature)) = report_of(kind) else {
        return Ok(0);
    };
    let n = node.display();
    let f = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(node)
        .map_err(|e| format!("open {n} failed: {e}"))?;
    if feature {
        // SAFETY: a feature-report ioctl on our own open fd with a buffer of the length the request
        // encodes.
        let rc = unsafe {
            libc::ioctl(
                f.as_raw_fd(),
                hidiocsfeature(bytes.len() as u64) as libc::Ioctl,
                bytes.as_mut_ptr(),
            )
        };
        if rc < 0 {
            return Err(format!(
                "ioctl HIDIOCSFEATURE on {n} failed: {}",
                std::io::Error::last_os_error()
            ));
        }
    } else {
        (&f).write_all(&bytes)
            .map_err(|e| format!("write to {n} failed: {e}"))?;
    }
    Ok(bytes.len())
}

/// An off command that went out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sent {
    /// The hidraw node it went to.
    pub node: PathBuf,
    /// The kind of command.
    pub kind: Kind,
    /// How many bytes were written.
    pub bytes: usize,
}

/// The off command for the Bluetooth pad `vendor:product` at `mac`, if its kind has one: Ok(Some) when
/// it went out, Ok(None) when the kind has none (link drop only), Err(text) when it has one that could
/// not be sent (no node, open, write or ioctl failed: the text says which). The caller logs it and
/// drops the link.
pub fn command_off(vendor: &str, product: &str, mac: &str) -> Result<Option<Sent>, String> {
    command_off_in(Path::new(SYS_CLASS_HIDRAW), vendor, product, mac)
}

/// [`command_off`] looking for the node under `sys_class_hidraw` (a stand-in in a test).
pub fn command_off_in(
    sys_class_hidraw: &Path,
    vendor: &str,
    product: &str,
    mac: &str,
) -> Result<Option<Sent>, String> {
    let kind = kind(vendor, product);
    if kind == Kind::LinkOnly {
        return Ok(None);
    }
    let (Some(v), Some(p)) = (hex16(vendor), hex16(product)) else {
        return Ok(None);
    };
    let node = find_hidraw(sys_class_hidraw, v, p, mac)
        .ok_or_else(|| format!("no hidraw node found for {vendor}:{product} at {mac}"))?;
    let bytes = send(kind, &node)?;
    tracing::info!(
        "pads: sent the {kind:?} off command ({bytes} bytes) to {}",
        node.display()
    );
    Ok(Some(Sent { node, kind, bytes }))
}

/// How long to wait for a pad to drop the link after its off command.
pub const GONE_WITHIN: Duration = Duration::from_millis(1500);
/// How often to look while waiting.
pub const GONE_EVERY: Duration = Duration::from_millis(50);

/// After the off command: waits until `there()` (is the pad's hidraw node still listed) says no, looking
/// at once and then every `every`, for at most `within`. Some(time waited) when it went, None when it
/// is still there after `within`. `sleep` does the waiting (a test passes one that only counts).
pub fn wait_gone(
    there: &mut dyn FnMut() -> bool,
    sleep: &mut dyn FnMut(Duration),
    within: Duration,
    every: Duration,
) -> Option<Duration> {
    let mut waited = Duration::ZERO;
    loop {
        if !there() {
            return Some(waited);
        }
        if waited >= within {
            return None;
        }
        sleep(every);
        waited += every;
    }
}

/// [`wait_gone`] for a pad as the kernel lists it: the real sysfs, the real clock, polling every
/// [`GONE_EVERY`] for at most `within` (the console's exit gives less than the order menu). The pad is
/// looked for by ids and MAC, not by node name (a number may be reused). The time returned is
/// measured, not counted, so the log shows what the scans and sleeps really took.
pub fn wait_gone_real(
    vendor: &str,
    product: &str,
    mac: &str,
    within: Duration,
) -> Option<Duration> {
    let (Some(v), Some(p)) = (hex16(vendor), hex16(product)) else {
        return None;
    };
    let t0 = std::time::Instant::now();
    wait_gone(
        &mut || find_hidraw(Path::new(SYS_CLASS_HIDRAW), v, p, mac).is_some(),
        &mut std::thread::sleep,
        within,
        GONE_EVERY,
    )
    .map(|_| t0.elapsed())
}

/// Is this BlueZ answer (from `Real::bluez_disconnect`) one that is no news after an off command that
/// went out: BlueZ does not know the pad (a pad InputPlumber reads over a bus BlueZ has not listed), or
/// it has no connection (the pad dropped it by itself in the meantime)? Any other answer (the bus, a
/// refused Disconnect) means the pad may still be connected.
pub fn bluez_benign(e: &str) -> bool {
    let e = e.to_ascii_lowercase();
    e.contains("does not know that controller")
        || e.contains("notconnected")
        || e.contains("not connected")
}

/// What one power-off attempt came to, for the log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The command went out and the pad dropped the link by itself after this many milliseconds.
    Went(u64),
    /// The command went out but the pad was still there after the wait (milliseconds), so the link was
    /// dropped through BlueZ (its answer: Ok, or why not).
    Stayed(u64, Result<(), String>),
    /// The command could not be sent (why); the link was dropped through BlueZ (its answer).
    Failed(String, Result<(), String>),
    /// This kind has no command; the link was dropped through BlueZ (its answer).
    LinkOnly(Result<(), String>),
}

/// One attempt, for [`log_line`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attempt {
    /// The pad's name.
    pub name: String,
    /// "vvvv:pppp".
    pub ids: String,
    /// The pad's MAC.
    pub mac: String,
    /// The node the command went to, if one was found.
    pub node: Option<PathBuf>,
    /// The kind of command.
    pub kind: Kind,
    /// Bytes sent (0 when nothing went out).
    pub sent: usize,
    /// How it ended.
    pub outcome: Outcome,
}

fn bluez_text(r: &Result<(), String>) -> String {
    match r {
        Ok(()) => "BlueZ disconnect ok".to_owned(),
        Err(e) => format!("BlueZ disconnect: {e}"),
    }
}

/// The one line of `pad-power.log` for an attempt: `when` (local time, as the caller wrote it), name,
/// vendor:product, MAC, node (or "no node"), kind, bytes sent, outcome. Tab-separated, no newline
/// inside (the pieces are flattened).
pub fn log_line(when: &str, a: &Attempt) -> String {
    let outcome = match &a.outcome {
        Outcome::Went(ms) => format!("pad went away by itself after {ms} ms (no BlueZ call)"),
        Outcome::Stayed(ms, bz) => format!(
            "pad still there after {ms} ms, its command was ignored; {}",
            bluez_text(bz)
        ),
        Outcome::Failed(why, bz) => format!("command failed: {why}; {}", bluez_text(bz)),
        Outcome::LinkOnly(bz) => format!("link only; {}", bluez_text(bz)),
    };
    let node = a
        .node
        .as_ref()
        .map_or_else(|| "no node".to_owned(), |n| n.display().to_string());
    let line = format!(
        "{when}\t{}\t{}\t{}\t{node}\t{:?}\t{} bytes\t{outcome}",
        a.name, a.ids, a.mac, a.kind, a.sent
    );
    line.replace(['\n', '\r'], " ")
}

/// The log's size at which the oldest half goes.
pub const LOG_LIMIT: usize = 64 * 1024;

/// Appends `line` to `file`, creating the folder; when the file passes [`LOG_LIMIT`] it is cut to its newest
/// half (at a line start) first.
pub fn append_log(file: &Path, line: &str) -> std::io::Result<()> {
    if let Some(d) = file.parent() {
        fs::create_dir_all(d)?;
    }
    if let Ok(old) = fs::read(file)
        && old.len() > LOG_LIMIT
    {
        let from = old.len() / 2;
        let at = old[from..]
            .iter()
            .position(|b| *b == b'\n')
            .map_or(old.len(), |i| from + i + 1);
        fs::write(file, &old[at..])?;
    }
    let mut f = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)?;
    writeln!(f, "{line}")
}

/// `$XDG_STATE_HOME/lutris-console` (an absolute XDG_STATE_HOME, else `~/.local/state`), the app's state
/// folder as `lco-ui` and `lco-ext` use it. Unlike `lco-ui`, a relative XDG_STATE_HOME is ignored (as the
/// XDG spec says) and a missing HOME gives None instead of /tmp: the log is then skipped, not misplaced.
pub fn state_dir() -> Option<PathBuf> {
    state_dir_in(
        std::env::var_os("XDG_STATE_HOME").map(PathBuf::from),
        std::env::var_os("HOME").map(PathBuf::from),
    )
}

/// [`state_dir`] for given environment values.
pub fn state_dir_in(xdg: Option<PathBuf>, home: Option<PathBuf>) -> Option<PathBuf> {
    let base = match xdg {
        Some(p) if p.is_absolute() => p,
        _ => home
            .filter(|h| !h.as_os_str().is_empty())?
            .join(".local/state"),
    };
    Some(base.join("lutris-console"))
}

/// The log's place: `pad-power.log` in [`state_dir`].
pub fn log_path() -> Option<PathBuf> {
    state_dir().map(|d| d.join("pad-power.log"))
}

/// The local time as "2026-12-11 14:03:07".
pub fn local_stamp() -> String {
    // SAFETY: localtime_r into our own struct
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            tm.tm_year + 1900,
            tm.tm_mon + 1,
            tm.tm_mday,
            tm.tm_hour,
            tm.tm_min,
            tm.tm_sec
        )
    }
}

/// Writes the attempt's line to the log (and to tracing). Never fails the power-off: a write error is a
/// warning.
pub fn record(a: &Attempt) {
    let line = log_line(&local_stamp(), a);
    tracing::info!("pads: power off: {line}");
    let Some(file) = log_path() else {
        tracing::warn!("pads: no state folder for pad-power.log");
        return;
    };
    if let Err(e) = append_log(&file, &line) {
        tracing::warn!("pads: could not write {}: {e}", file.display());
    }
}

#[cfg(test)]
#[path = "pad_power_tests.rs"]
mod tests;
