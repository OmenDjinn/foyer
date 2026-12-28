//! Consent: what the user is shown before an extension may run, and the hash that decides
//! whether consent must be asked again (protocol.md section 9).

use crate::discover::Origin;
use crate::manifest::{Manifest, Permissions};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::path::Path;

/// The one plain sentence about what the host cannot enforce.
pub const HONESTY: &str = "This extension runs as a normal program with your user rights. The app limits what it does through the app (network access, running programs, keys), but it cannot stop the program from doing other things on its own, so only allow extensions you trust.";

/// The same, when the extension runs in the sandbox (protocol.md section 3a).
pub const HONESTY_SANDBOXED: &str = "This extension runs in a sandbox: it sees only its own folders, the folders listed here and no network of its own (it reaches the sites listed here only through the app). It still runs with your user rights inside that box, and programs it starts through the app are not in the box, so only allow extensions you trust.";

/// The events the app sends in this version. `game.started` and `library.changed` have no
/// sender yet (phase 8, with the library sources); they can be subscribed to but never arrive.
pub const DELIVERED_EVENTS: &[&str] = &[
    "downloads.done",
    "app.started",
    "app.stopping",
    "game.starting",
    "game.start_failed",
    "game.stopped",
    "game.selected",
    "settings.changed",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Risk {
    High,
    Medium,
    Low,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConsentLine {
    pub risk: Risk,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ConsentScreen {
    pub name: String,
    pub author: String,
    pub summary: String,
    pub version: String,
    pub lines: Vec<ConsentLine>,
    /// `bundled`, `user` or `dev`.
    pub origin: &'static str,
    /// A folder in the user's extensions folder with the id of a bundled extension: it replaces
    /// the bundled one and does not inherit its consent or saved keys.
    pub replaces_bundled: bool,
    pub honesty: &'static str,
    /// The consent value of what this screen shows (see `ExtHost::consent_prompt`). Empty
    /// when the screen was built without reading the folder.
    pub hash: String,
    /// Cancel is the default button and B.
    pub default_button: &'static str,
}

fn sorted(v: &[String]) -> Vec<String> {
    let mut v: Vec<String> = v.to_vec();
    v.sort();
    v.dedup();
    v
}

/// Canonical JSON of the permission table (every key present, lists sorted).
pub fn canonical_permissions(p: &Permissions) -> String {
    let mut v = serde_json::json!({
        "events": sorted(&p.events),
        "fs_read": sorted(&p.fs_read),
        "fs_write": sorted(&p.fs_write),
        "game_paths": p.game_paths,
        "launch": p.launch,
        "lutris_write": p.lutris_write,
        "network": sorted(&p.network),
        "spawn": sorted(&p.spawn),
    });
    // 1.2: only when asked for, so that the record of every older extension keeps its text (and its hash)
    if p.downloads {
        v["downloads"] = serde_json::json!(true);
    }
    if p.nexus {
        v["nexus"] = serde_json::json!(true);
    }
    // 1.3, the same way
    if !p.game_files.is_empty() {
        v["game_files"] = serde_json::json!(sorted(&p.game_files));
    }
    // serde_json maps are ordered by key, so this string is canonical
    v.to_string()
}

/// sha256 hex of the canonical permission table.
pub fn perms_hash(p: &Permissions) -> String {
    crate::digest::sha256_hex(canonical_permissions(p).as_bytes())
}

/// Hash of everything the host decides from the manifest, plus where the folder came from.
/// Part one of the stored consent value (see [`consent_hash`]).
///
/// It covers the permission table, the whole `[run]` table (command, env, start mode, limits),
/// the action table (`open_url`, `command`, `rpc`: the consent screen names the sites), whether a
/// secret setting exists, and the origin (bundled, user or dev folder). The origin
/// matters: a folder in the user's extensions folder that shadows a bundled one with the same
/// id is a different program and must not inherit the bundled one's consent.
pub fn manifest_hash(m: &Manifest, origin: Origin) -> String {
    let run = m.run.as_ref().map(|r| {
        serde_json::json!({
            "command": r.command,
            "env": r.env,
            "idle_exit_s": r.idle_exit_s,
            "max_concurrency": r.max_concurrency,
            "start": r.start,
        })
    });
    let v = serde_json::json!({
        "id": m.id,
        "origin": origin_tag(origin),
        "permissions": canonical_permissions(&m.permissions),
        "run": run,
        "actions": m.actions.iter().map(|a| serde_json::json!({
            "id": a.id,
            "open_url": a.open_url,
            "command": a.command,
            "rpc": a.rpc,
            "long_running": a.long_running,
        })).collect::<Vec<_>>(),
        "secret_setting": m.settings.iter().any(|s| s.ty == "secret"),
        "setting_keys": m.settings.iter().map(|s| format!("{}:{}", s.key, s.ty)).collect::<Vec<_>>(),
    });
    crate::digest::sha256_hex(v.to_string().as_bytes())
}

pub fn origin_tag(o: Origin) -> &'static str {
    match o {
        Origin::Bundled => "bundled",
        Origin::User => "user",
        Origin::Extra => "dev",
    }
}

/// The most files and bytes the content hash reads. Both are at or above the install limits
/// (`discover::MAX_PACKAGE_FILES`, `MAX_PACKAGE_BYTES`), so everything that can be installed is
/// covered. A folder over them gets no hash at all and can never be consented to: the hash
/// never skips contents and keeps only a name and size (r2a-xd1-1).
pub const CONTENT_MAX_FILES: usize = 20_000;
pub const CONTENT_MAX_BYTES: u64 = 512 * 1024 * 1024;

/// What the hash leaves out: `__pycache__` folders (byte code the language runtime writes next to
/// a program that is not sandboxed) and the two files of the top-level `.git` folder that
/// `git status` rewrites (`index` and `index.lock`). Everything else counts, `.git`, `.hg`, `.svn`
/// and `.jj` included: Python can import from any folder, so code placed there is a change. A data
/// file written into the folder could be code too, so it is a change as well.
fn skipped(dir: &Path, parent: &Path, name: &str, is_dir: bool) -> bool {
    if is_dir {
        return name == "__pycache__";
    }
    matches!(name, "index" | "index.lock") && parent == dir.join(".git")
}

/// Hash of the names and contents of every file in the folder (`__pycache__` and git's own
/// `.git/index` left out; symlinks hash their target text, never the file behind them; only regular
/// files are opened). Every byte is read, streaming. `Err` when the folder has more than
/// [`CONTENT_MAX_FILES`] files or [`CONTENT_MAX_BYTES`] bytes: such a folder cannot be consented to.
pub fn content_hash(dir: &Path) -> Result<String, String> {
    content_hash_limited(dir, CONTENT_MAX_FILES, CONTENT_MAX_BYTES)
}

/// [`content_hash`] with other limits (tests).
pub fn content_hash_limited(
    dir: &Path,
    max_files: usize,
    max_bytes: u64,
) -> Result<String, String> {
    let too_big = || {
        format!(
            "the folder is too big to check (more than {max_files} files or {} MiB)",
            max_bytes / 1024 / 1024
        )
    };
    let mut h = Sha256::new();
    let mut stack = vec![dir.to_path_buf()];
    let (mut files, mut bytes) = (0usize, 0u64);
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        let mut es: Vec<_> = rd.flatten().collect();
        es.sort_by_key(|e| e.file_name());
        // stack is LIFO: push dirs in reverse so the walk order is stable either way
        let mut dirs = vec![];
        for e in es {
            let name = e.file_name();
            let Ok(ft) = e.file_type() else { continue };
            if skipped(dir, &d, &name.to_string_lossy(), ft.is_dir()) {
                continue;
            }
            let rel = e.path();
            let rel = rel
                .strip_prefix(dir)
                .unwrap_or(&rel)
                .to_string_lossy()
                .into_owned();
            h.update((rel.len() as u64).to_le_bytes());
            h.update(rel.as_bytes());
            if ft.is_symlink() {
                h.update(b"L");
                let t = std::fs::read_link(e.path()).unwrap_or_default();
                h.update(t.to_string_lossy().as_bytes());
            } else if ft.is_dir() {
                h.update(b"D");
                dirs.push(e.path());
            } else if !ft.is_file() {
                // a FIFO, socket or device: opening it could block for ever; name and kind only
                h.update(b"O");
            } else {
                files += 1;
                if files > max_files {
                    return Err(too_big());
                }
                h.update(b"F");
                match std::fs::File::open(e.path()) {
                    Ok(mut f) => {
                        // the length is what was read, not what a stat said a moment before
                        let mut body = Sha256::new();
                        let mut n_total = 0u64;
                        let mut buf = [0u8; 65536];
                        loop {
                            match std::io::Read::read(&mut f, &mut buf) {
                                Ok(0) => break,
                                Ok(n) => {
                                    n_total += n as u64;
                                    bytes += n as u64;
                                    if bytes > max_bytes {
                                        return Err(too_big());
                                    }
                                    body.update(&buf[..n]);
                                }
                                Err(_) => {
                                    body.update(b"read error");
                                    break;
                                }
                            }
                        }
                        h.update(n_total.to_le_bytes());
                        h.update(body.finalize());
                    }
                    Err(_) => h.update(b"unreadable"),
                }
            }
        }
        dirs.reverse();
        stack.extend(dirs);
    }
    Ok(crate::digest::hex(&h.finalize()))
}

/// What is stored when the user presses Allow:
/// `v3:<manifest hash>:<content hash or "-">:<b or p>`. The last part says whether the
/// extension ran in the sandbox (`b`) or as a plain program (`p`) when it was allowed.
/// Only folders in the user's extensions folder get a content hash: bundled folders ship with
/// the app and dev folders (`$LCO_EXTENSIONS_DIR`) change all the time. The content part is
/// checked when the program is started; the manifest part on every call.
/// `Err` when the folder is too big to hash.
pub fn consent_hash(
    m: &Manifest,
    origin: Origin,
    dir: Option<&Path>,
    sandboxed: bool,
) -> Result<String, String> {
    let content = match (origin, dir) {
        (Origin::User, Some(d)) => content_hash(d)?,
        _ => "-".into(),
    };
    Ok(format!(
        "v3:{}:{}:{}",
        manifest_hash(m, origin),
        content,
        if sandboxed { "b" } else { "p" }
    ))
}

/// Does the stored value still fit this manifest? With `check_content` the folder is read and
/// hashed too (at start and when granting); without it only the manifest part is compared.
/// `sandboxed` is how the extension would run now: consent given for a sandboxed run does not
/// cover a plain start (the screen the user agreed to said "sandbox"); the other way round is
/// fine. Values of the older format (`v2`) never match: they carry no sandbox state.
pub fn consent_matches(
    stored: &str,
    m: &Manifest,
    origin: Origin,
    dir: Option<&Path>,
    check_content: bool,
    sandboxed: bool,
) -> bool {
    consent_matches_with(
        stored,
        m,
        origin,
        dir,
        check_content,
        sandboxed,
        &content_hash,
    )
}

/// [`consent_matches`] with the way the folder's content hash is made chosen (the host caches it).
pub fn consent_matches_with(
    stored: &str,
    m: &Manifest,
    origin: Origin,
    dir: Option<&Path>,
    check_content: bool,
    sandboxed: bool,
    hash_of: &dyn Fn(&Path) -> Result<String, String>,
) -> bool {
    let mut it = stored.splitn(4, ':');
    let (Some("v3"), Some(mh), Some(ch), Some(sb)) = (it.next(), it.next(), it.next(), it.next())
    else {
        return false;
    };
    if mh != manifest_hash(m, origin) {
        return false;
    }
    if !matches!(sb, "b" | "p") || (sb == "b" && !sandboxed && m.run.is_some()) {
        return false;
    }
    if ch == "-" {
        return origin != Origin::User;
    }
    if !check_content {
        return true;
    }
    dir.is_some_and(|d| hash_of(d).is_ok_and(|c| c == ch))
}

const MAX_LINES: usize = 12;
const MAX_LINE_CHARS: usize = 200;
/// The longest host, folder or program name a manifest may ask for: its line holds the longest
/// prefix and suffix of [`list_lines`] and still fits [`MAX_LINE_CHARS`].
const MAX_NAME_CHARS: usize = 120;

fn cap_chars(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(n.saturating_sub(1)).collect();
        t.push('\u{2026}');
        t
    }
}

/// Is this network entry too wide to be an ordinary site (a whole top-level domain, a public
/// suffix, an IP address, localhost)? The manifest check refuses these; the consent screen
/// still says so in case one gets through.
pub fn network_entry_wide(entry: &str) -> bool {
    let e = entry.to_ascii_lowercase();
    let bare = e.strip_prefix("*.").unwrap_or(&e);
    let labels: Vec<&str> = bare.split('.').collect();
    let is_ip = bare.parse::<std::net::IpAddr>().is_ok()
        || (labels.len() == 4 && labels.iter().all(|l| l.parse::<u8>().is_ok()))
        || bare.contains(':');
    let wildcard = e.starts_with("*.");
    let public_suffix = PUBLIC_SUFFIXES.contains(&bare);
    is_ip
        || bare == "localhost"
        || labels.len() < 2
        || (wildcard && public_suffix)
        || bare.ends_with(".localhost")
        || bare.ends_with(".local")
        || bare.ends_with(".internal")
}

/// The wide suffixes people might write after `*.` (not the whole public suffix list).
const PUBLIC_SUFFIXES: &[&str] = &[
    "co.uk",
    "org.uk",
    "ac.uk",
    "gov.uk",
    "com.au",
    "net.au",
    "org.au",
    "co.jp",
    "co.nz",
    "co.za",
    "com.br",
    "com.cn",
    "com.mx",
    "co.in",
    "co.kr",
    "com.tr",
    "com.tw",
    "com.ar",
    "github.io",
    "gitlab.io",
    "pages.dev",
    "herokuapp.com",
    "appspot.com",
    "cloudfront.net",
    "amazonaws.com",
    "blogspot.com",
    "netlify.app",
    "vercel.app",
    "workers.dev",
    "web.app",
    "firebaseapp.com",
];

/// The host of an https link, the way a browser reads it (the `url` crate): lower case, no
/// trailing dot, an IP number written in short or hex form comes out as dotted decimal. A
/// backslash anywhere or a link that does not parse has no host, so the text after an `@`
/// or a `\` cannot pass for the site the browser would go to (r24-BC-1).
pub fn url_host(u: &str) -> Option<String> {
    if !u.starts_with("https://") || u.contains('\\') {
        return None;
    }
    let p = url::Url::parse(u).ok()?;
    let host = p.host_str()?.trim_end_matches('.').to_ascii_lowercase();
    (!host.is_empty()).then_some(host)
}

fn add(v: &mut Vec<ConsentLine>, risk: Risk, text: String) {
    v.push(ConsentLine {
        risk,
        // permission strings come from the manifest: a newline or escape code in one must not
        // add a fake line or move the cursor (r11-EB-3)
        text: cap_chars(&clean_display(&text), MAX_LINE_CHARS),
    });
}

/// A list of names (hosts, folders, programs) as one line when it fits, else as several lines
/// that each start with `prefix`: a name is never cut and never left out of the screen (r2b-ext-1-1).
fn list_lines(v: &mut Vec<ConsentLine>, risk: Risk, prefix: &str, items: &[String], suffix: &str) {
    let mut line = String::new();
    let mut n = 0;
    for it in items {
        let it = clean_display(it);
        let next = if n == 0 {
            format!("{prefix}{it}")
        } else {
            format!("{line}, {it}")
        };
        if n > 0 && next.chars().count() + suffix.chars().count() > MAX_LINE_CHARS {
            add(v, risk, format!("{line}{suffix}"));
            line = format!("{prefix}{it}");
            n = 1;
        } else {
            line = next;
            n += 1;
        }
    }
    if n > 0 {
        add(v, risk, format!("{line}{suffix}"));
    }
}

/// How many sites the "can send them to" lines may name before they point at the "Can contact"
/// lines instead (a long list would repeat itself over several lines).
const REPEAT_NAMES_MAX_CHARS: usize = 60;

/// Plain-words permission lines, high risk first (protocol.md section 9). At most 12 lines of at
/// most 200 characters, so a long manifest cannot push the Allow button off the screen. The
/// "not sandboxed" and secret-key lines are never cut: the permission lines make room.
pub fn lines(m: &Manifest) -> Vec<ConsentLine> {
    lines_for(m, crate::supervisor::sandbox_available())
}

/// The lines for a machine with (`sandboxed`) or without the sandbox.
pub fn lines_for(m: &Manifest, sandboxed: bool) -> Vec<ConsentLine> {
    lines_reserving(m, 0, sandboxed)
}

/// [`lines_for`] with `reserve` slots left free for lines the caller adds afterwards (the
/// "Replaces..." line), so the total still fits in [`MAX_LINES`].
fn lines_reserving(m: &Manifest, reserve: usize, sandboxed: bool) -> Vec<ConsentLine> {
    let (mut v, pinned) = lines_parts(m, sandboxed);
    v.sort_by_key(|l| l.risk);
    let room = MAX_LINES.saturating_sub(reserve + pinned.len());
    if v.len() > room {
        let more = v.len() - (room - 1);
        v.truncate(room - 1);
        v.push(ConsentLine {
            risk: Risk::Medium,
            text: format!("and {more} more permissions in the manifest"),
        });
    }
    v.extend(pinned);
    v.sort_by_key(|l| l.risk);
    v
}

/// Why a manifest's permissions cannot be shown whole on the consent screen, if they cannot
/// (r2b-ext-1-1): a name longer than a line, or more lines than the screen holds. A screen that
/// cut a host or folder away would ask the user to allow something they were not shown, so the
/// manifest is refused instead (the manifest check calls this).
pub fn fit_error(m: &Manifest) -> Option<String> {
    let p = &m.permissions;
    let names = p
        .spawn
        .iter()
        .chain(&p.network)
        .chain(&p.fs_read)
        .chain(&p.fs_write);
    for n in names {
        if clean_display(n).chars().count() > MAX_NAME_CHARS {
            return Some(format!(
                "\"{}...\" is longer than {MAX_NAME_CHARS} characters: the consent screen cannot show it in full",
                n.chars().take(40).collect::<String>()
            ));
        }
    }
    // the worst case: no sandbox (one more pinned line) and a replaced shipped extension (one more line)
    let (v, pinned) = lines_parts(m, false);
    let room = MAX_LINES - 1 - pinned.len();
    if v.len() > room {
        return Some(format!(
            "its permissions take {} lines on the consent screen and only {room} fit: ask for less, or for fewer separate folders and programs",
            v.len()
        ));
    }
    None
}

/// The permission lines and the lines that are never cut ([`lines_reserving`] fits them).
fn lines_parts(m: &Manifest, sandboxed: bool) -> (Vec<ConsentLine>, Vec<ConsentLine>) {
    let p = &m.permissions;
    let mut v = vec![];
    let mut pinned = vec![];
    if !p.spawn.is_empty() {
        // host.exec children run outside the sandbox, with the rights of the user
        list_lines(
            &mut v,
            Risk::High,
            "Can run: ",
            &p.spawn,
            " (outside the sandbox, with your rights)",
        );
    }
    // a program that runs whatever it is given: the permission is then "run any code"
    let any: Vec<&str> = p
        .spawn
        .iter()
        .map(|s| s.rsplit('/').next().unwrap_or(s))
        .filter(|b| is_interpreter(b))
        .collect();
    if !any.is_empty() {
        let any: Vec<String> = any.iter().map(|s| s.to_string()).collect();
        list_lines(
            &mut v,
            Risk::High,
            "Can run any code on this computer (through ",
            &any,
            ")",
        );
    }
    if p.launch {
        add(
            &mut v,
            Risk::High,
            "Can start games or commands, and cancel game launches".into(),
        );
    }
    if p.lutris_write {
        add(
            &mut v,
            Risk::High,
            "Can change Lutris categories and per-game settings".into(),
        );
    }
    for f in &p.fs_write {
        add(&mut v, Risk::High, format!("Can write to {f}"));
    }
    if !p.game_files.is_empty() {
        let ids: Vec<String> = p
            .game_files
            .iter()
            .filter_map(|g| crate::manifest::game_files_appid(g))
            .map(|n| n.to_string())
            .collect();
        list_lines(
            &mut v,
            Risk::High,
            "Can add, change and delete files in the game folder, the Mods folder beside it and the Windows drive (saves included) of these Steam games: ",
            &ids,
            "",
        );
    }
    let wide: Vec<&String> = p.network.iter().filter(|n| network_entry_wide(n)).collect();
    if !wide.is_empty() {
        let wide: Vec<String> = wide.iter().map(|s| s.to_string()).collect();
        list_lines(
            &mut v,
            Risk::High,
            "Can contact very wide address ranges: ",
            &wide,
            "",
        );
    }
    for f in &p.fs_read {
        add(&mut v, Risk::Medium, format!("Can read {f}"));
    }
    if p.game_paths {
        add(
            &mut v,
            Risk::Medium,
            "Sees where each game is installed".into(),
        );
    }
    if p.downloads {
        add(
            &mut v,
            Risk::High,
            "Can make the console download files from the websites listed above into the Downloads folder, and see its own downloads".into(),
        );
    }
    if p.nexus {
        add(
            &mut v,
            Risk::Medium,
            "Can look mods up and fetch download links on Nexus Mods through the console's own account (the key stays in the console)".into(),
        );
    }
    if !p.network.is_empty() {
        list_lines(&mut v, Risk::Medium, "Can contact ", &p.network, "");
    }
    // the sites the lines below send to: named when the list is short, else "the sites above"
    // (the "Can contact" lines carry every name in full)
    let net_names = p.network.join(", ");
    let net_ref = if net_names.chars().count() <= REPEAT_NAMES_MAX_CHARS {
        net_names
    } else {
        "any of the sites listed under \"Can contact\"".to_string()
    };
    // a metadata, library or events extension with network access is handed the names and ids
    // of the games it is asked about (the host does not narrow them to its match list)
    if !p.network.is_empty()
        && (m.has_kind("metadata") || m.has_kind("library") || m.has_kind("achievements"))
    {
        add(
            &mut v,
            Risk::Medium,
            format!(
                "Receives the names and ids of the games it is asked about, and can send them to {net_ref}"
            ),
        );
    }
    // only events the app really sends: a line for an event that never comes would promise
    // something that does not happen (README: what is not wired)
    let told: Vec<&str> = p
        .events
        .iter()
        .map(|e| e.as_str())
        .filter(|e| DELIVERED_EVENTS.contains(e))
        .collect();
    if !told.is_empty() {
        let text = if p.network.is_empty() {
            format!("Is told when: {}", told.join(", "))
        } else {
            format!(
                "Is told when: {}. With network access it can learn which games you play and when, and send that to {net_ref}",
                told.join(", ")
            )
        };
        add(&mut v, Risk::Medium, text);
    }
    // links the extension's own actions open in the browser
    let mut hosts: Vec<String> = m
        .actions
        .iter()
        .filter_map(|a| a.open_url.as_deref().and_then(url_host))
        .collect();
    hosts.sort();
    hosts.dedup();
    if !hosts.is_empty() {
        list_lines(
            &mut v,
            Risk::Low,
            "Opens links in your browser: ",
            &hosts,
            "",
        );
    }
    if m.settings.iter().any(|s| s.ty == "secret") {
        add(&mut pinned, Risk::Medium, "Stores keys you enter; once it has a key it can send it anywhere its process can reach".into());
    }
    if let Some(r) = &m.run {
        // which program the allow starts (r22-HC-7): the command as written in the manifest
        add(
            &mut pinned,
            Risk::Low,
            format!("Starts this program when it runs: {}", r.command.join(" ")),
        );
        if !sandboxed {
            add(&mut pinned, Risk::Medium, "Is not sandboxed: it runs as a normal program and can read your files and other extensions' saved keys, whatever is listed above".into());
        } else if v.is_empty() {
            add(
                &mut pinned,
                Risk::Low,
                "Asks for nothing: it runs in a sandbox with only its own folders".into(),
            );
        }
    } else if v.is_empty() && pinned.is_empty() {
        add(
            &mut pinned,
            Risk::Low,
            "Asks for nothing and runs no program of its own".into(),
        );
    }
    (v, pinned)
}

/// Shells and language runtimes: allowing one of them lets the extension run any code, outside
/// the sandbox (`host.exec` children are not sandboxed).
pub fn is_interpreter(base: &str) -> bool {
    let b = base.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
    matches!(
        b,
        "sh" | "bash"
            | "dash"
            | "zsh"
            | "fish"
            | "ksh"
            | "csh"
            | "tcsh"
            | "python"
            | "perl"
            | "ruby"
            | "node"
            | "nodejs"
            | "lua"
            | "php"
            | "env"
            | "awk"
            | "gawk"
            | "wine"
            | "xargs"
            | "find"
            | "busybox"
            | "deno"
            | "bun"
            | "git"
            | "ssh"
            | "tar"
            | "make"
            | "sed"
            | "gdbus"
            | "dbus-send"
            | "systemd-run"
            | "lutris"
            | "wineboot"
    )
}

/// Text taken from a manifest for display: control characters (escape sequences) and bidi
/// overrides are dropped; a newline in a summary becomes a space.
pub fn clean_display(s: &str) -> String {
    let cs: Vec<char> = s.chars().collect();
    cs.iter()
        .enumerate()
        .filter_map(|(i, &c)| match c {
            '\n' | '\r' | '\t' => Some(' '),
            c if crate::manifest::display_char_is_unsafe(
                i.checked_sub(1).map(|j| cs[j]),
                c,
                cs.get(i + 1).copied(),
            ) =>
            {
                None
            }
            c => Some(c),
        })
        .collect()
}

/// The consent screen for what this machine can do: with bubblewrap the sandbox text, without
/// it the plain "not sandboxed" text.
pub fn screen(m: &Manifest) -> ConsentScreen {
    screen_for(
        m,
        Origin::User,
        false,
        crate::supervisor::sandbox_available(),
    )
}

/// The consent screen for a folder of the given origin; `sandboxed` picks the sandbox or the
/// plain "not sandboxed" wording.
pub fn screen_for(
    m: &Manifest,
    origin: Origin,
    replaces_bundled: bool,
    sandboxed: bool,
) -> ConsentScreen {
    let mut lines = lines_reserving(m, usize::from(replaces_bundled), sandboxed);
    if replaces_bundled {
        lines.insert(
            0,
            ConsentLine {
                risk: Risk::High,
                text: format!("Replaces the extension that ships with the app under the same id ({}). It does not get that one's permissions or saved keys", m.id),
            },
        );
    }
    ConsentScreen {
        name: cap_chars(&clean_display(&m.name), 60),
        author: cap_chars(&clean_display(&m.author), 80),
        summary: cap_chars(&clean_display(&m.summary), 300),
        version: cap_chars(&clean_display(&m.version), 32),
        lines,
        origin: origin_tag(origin),
        replaces_bundled,
        honesty: if sandboxed {
            HONESTY_SANDBOXED
        } else {
            HONESTY
        },
        hash: String::new(),
        default_button: "cancel",
    }
}

/// Shipped extensions that declare nothing but events and no network need no consent
/// (protocol.md section 1).
pub fn bundled_needs_no_consent(m: &Manifest) -> bool {
    let p = &m.permissions;
    p.network.is_empty()
        && p.fs_read.is_empty()
        && p.fs_write.is_empty()
        && p.spawn.is_empty()
        && !p.launch
        && !p.lutris_write
        && !p.game_paths
        && !p.downloads
        && !p.nexus
        && p.game_files.is_empty()
        && !m.settings.iter().any(|s| s.ty == "secret")
}

// ---- the app's own questions for an extension (protocol 1.1, protocol.md 9.1; spec 8.4, D69) ----

/// Extension text in the app's confirmation window: at most this many characters ...
pub const EXT_TEXT_MAX_CHARS: usize = 300;
/// ... and this many lines (counted after cleaning).
pub const EXT_TEXT_MAX_LINES: usize = 6;
/// The visible mark of a cut.
pub const EXT_TEXT_CUT: &str = "...";

/// An extension's own words (a summary, an author, a confirm question, a prompt title or body) as
/// the confirmation window shows them, below the app's "From <name>" line (spec 8.4, D69).
/// Cleaning comes first: control characters, line and paragraph separators (U+2028, U+2029),
/// zero-width and bidi characters are dropped ([`clean_display`]), so no character can add a line
/// or reorder text. A one-line text (`multiline = false`) turns newlines and tabs into spaces, so
/// a forged line such as "[Low] Asks for nothing" cannot appear on its own line; a body
/// (`multiline = true`) keeps its newlines, and its lines are counted after cleaning. Then the
/// text is cut to [`EXT_TEXT_MAX_LINES`] lines and [`EXT_TEXT_MAX_CHARS`] characters, the cut
/// marked with [`EXT_TEXT_CUT`] and included in the count. Nothing of it ever becomes a button
/// label or the default button.
pub fn ext_text(s: &str, multiline: bool) -> String {
    let mut lines: Vec<String> = if multiline {
        s.split('\n').map(clean_display).collect()
    } else {
        vec![clean_display(s)]
    };
    // trailing blank lines say nothing
    while lines.len() > 1 && lines.last().is_some_and(|l| l.trim().is_empty()) {
        lines.pop();
    }
    let mut cut = lines.len() > EXT_TEXT_MAX_LINES;
    lines.truncate(EXT_TEXT_MAX_LINES);
    let text = lines.join("\n");
    let mut chars: Vec<char> = text.chars().collect();
    let room = EXT_TEXT_MAX_CHARS - EXT_TEXT_CUT.len();
    if chars.len() > EXT_TEXT_MAX_CHARS || (cut && chars.len() > room) {
        chars.truncate(room);
        cut = true;
    }
    let mut out: String = chars.into_iter().collect();
    if cut {
        out = out.trim_end().to_string();
        out.push_str(EXT_TEXT_CUT);
    }
    out
}

/// Which question the app asks for an extension. All four are answered in the app's own
/// confirmation window, never in a theme (D34, D67, D69).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum QuestionKind {
    /// The consent screen before an extension first runs (or after its permissions changed).
    Consent,
    /// Removing an installed extension.
    Remove,
    /// An action that asks first (`confirm` in `[[action]]`, and every `command` action).
    Action,
    /// The extension's own `host.ui.prompt` of kind `confirm`.
    Prompt,
}

/// What the confirmation window shows for one [`QuestionKind`]. Everything but `ext_text` is
/// written by the app; `ext_text` is the extension's own words through [`ext_text`]. The buttons
/// are always Cancel (focused first, the default) and `action`; no extension text sets them.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ExtQuestion {
    pub kind: QuestionKind,
    /// The window title, written by the app.
    pub title: String,
    /// "From <extension name>": the app's line above the extension's words.
    pub source: String,
    /// Lines the app builds: for consent the permission lines with their risk word (never cut;
    /// [`fit_error`] refuses a manifest whose lines do not fit), for an action what it does.
    pub app_lines: Vec<ConsentLine>,
    /// The extension's own words, cleaned and cut; may be empty.
    pub ext_text: String,
    /// The accept button: "Allow", "Run" or "Remove".
    pub action: &'static str,
    /// The other button; it is the default.
    pub cancel: &'static str,
    /// Draw the accept button as dangerous.
    pub danger: bool,
}

/// An extension's name as the app writes it: cleaned, at most 60 characters.
fn shown_name(name: &str) -> String {
    let n = cap_chars(&clean_display(name), 60);
    if n.trim().is_empty() {
        "an extension".into()
    } else {
        n
    }
}

impl ExtQuestion {
    fn new(kind: QuestionKind, name: &str, title: String, action: &'static str) -> ExtQuestion {
        ExtQuestion {
            kind,
            title,
            source: format!("From {}", shown_name(name)),
            app_lines: vec![],
            ext_text: String::new(),
            action,
            cancel: "Cancel",
            danger: false,
        }
    }

    /// The consent question: the permission lines of the screen, then the extension's own
    /// words: "by <author>" on its own line, then the summary (spec 4.4: both are extension
    /// text). Each is cleaned to one line first, then the two are cut together by
    /// [`ext_text`]; the author comes first so that a long summary cannot cut it away.
    pub fn consent(c: &ConsentScreen) -> ExtQuestion {
        let mut q = ExtQuestion::new(
            QuestionKind::Consent,
            &c.name,
            format!("Allow {}?", shown_name(&c.name)),
            "Allow",
        );
        q.app_lines = c.lines.clone();
        let author = ext_text(&c.author, false).trim().to_string();
        let summary = ext_text(&c.summary, false);
        q.ext_text = match (author.is_empty(), summary.trim().is_empty()) {
            (true, _) => summary,
            (false, true) => format!("by {author}"),
            (false, false) => ext_text(&format!("by {author}\n{summary}"), true),
        };
        q.danger = c.lines.iter().any(|l| l.risk == Risk::High);
        q
    }

    /// Removing an extension: nothing of the extension's own words.
    pub fn remove(name: &str) -> ExtQuestion {
        let mut q = ExtQuestion::new(
            QuestionKind::Remove,
            name,
            format!("Remove {}?", shown_name(name)),
            "Remove",
        );
        q.danger = true;
        q
    }

    /// An action that asks: the app says what runs (`kind = "command"` runs a program on this
    /// computer); the extension's confirm text, if any, comes last.
    pub fn action(name: &str, label: &str, kind: &str, confirm: Option<&str>) -> ExtQuestion {
        let label = cap_chars(&clean_display(label), 60);
        let mut q = ExtQuestion::new(
            QuestionKind::Action,
            name,
            format!("Run \"{label}\"?"),
            "Run",
        );
        if kind == "command" {
            q.app_lines.push(ConsentLine {
                risk: Risk::High,
                text: "It runs a command on this computer.".into(),
            });
            q.danger = true;
        }
        q.ext_text = confirm.map(|t| ext_text(t, false)).unwrap_or_default();
        q
    }

    /// The extension's own confirm prompt (`host.ui.prompt`, kind `confirm`): its title and body
    /// are its words, so both go below the app's line; the body keeps its lines (at most 6).
    pub fn prompt(name: &str, title: &str, body: &str) -> ExtQuestion {
        let mut q = ExtQuestion::new(
            QuestionKind::Prompt,
            name,
            format!("{} asks", shown_name(name)),
            "Allow",
        );
        let (title, body) = prompt_text(title, body);
        q.ext_text = match (title.is_empty(), body.is_empty()) {
            (true, _) => body,
            (false, true) => title,
            (false, false) => format!("{title}\n{body}"),
        };
        q
    }
}

/// The title and body of an extension's confirm prompt as the app's window shows them (spec
/// 8.4, D69; protocol.md 9.1): the title one line, and title and body together cut as one text
/// by [`ext_text`] (at most [`EXT_TEXT_MAX_LINES`] lines and [`EXT_TEXT_MAX_CHARS`]
/// characters, the title's line counted). Returns `(title, body)`; either may be empty.
/// [`ExtQuestion::prompt`] shows the same words, and the host's prompt filter
/// (`host::sanitize_prompt`) hands them to the app.
pub fn prompt_text(title: &str, body: &str) -> (String, String) {
    let title = ext_text(title, false);
    if title.is_empty() {
        return (String::new(), ext_text(body, true));
    }
    if body.trim().is_empty() {
        return (title, String::new());
    }
    let joined = ext_text(&format!("{title}\n{body}"), true);
    match joined.split_once('\n') {
        Some((t, b)) => (t.to_string(), b.to_string()),
        None => (joined, String::new()),
    }
}
