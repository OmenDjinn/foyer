//! SCSKiller as the Shaders page needs it, without a window: reading `status --json` and the queue's lines, and every word
//! of the page. (Theme API 1.23 `Shaders`.) SPDX-License-Identifier: GPL-3.0-only
use serde_json::Value as J;
use std::collections::HashSet;

/// What a game's `status` says, as a closed set (`Other` for a word a newer SCSKiller adds).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Unsupported,
    NeedsRecording,
    Ready,
    Warmed,
    Stale,
    NeedsOfflineSession,
    NeedsSteamStart,
    Other,
}

#[derive(Clone, Debug, Default)]
pub struct LastPlay {
    pub seconds: f64,
    pub requests: u64,
    pub from_library: u64,
    pub cache_hits: u64,
    pub compiles: u64,
    /// the worst COMPILE while playing, not the longest frame
    pub worst_ms: f64,
    /// 1.28: compiled while the game started or loaded
    pub startup_compiles: u64,
}

#[derive(Clone, Debug)]
pub struct Game {
    pub id: String,
    pub name: String,
    pub store: String,
    pub kind: Kind,
    pub reason: String,
    pub anti_cheat: Option<String>,
    pub engine: Option<String>,
    pub api: Option<String>,
    pub known_stutter: Option<String>,
    pub middleware: Vec<String>,
    pub shaders: Option<u64>,
    pub pipelines: Option<u64>,
    pub estimate_seconds: Option<f64>,
    pub estimate_bytes: Option<u64>,
    pub cache_bytes: Option<u64>,
    pub warmed_at: Option<String>,
    pub warmed_driver: Option<String>,
    pub warm_seconds: Option<f64>,
    pub refused: Option<String>,
    pub covered_percent: Option<i64>,
    pub new_pipelines: Option<u64>,
    pub recorder_installed: bool,
    pub recorder_off_why: Option<String>,
    pub recorded_pipelines: Option<u64>,
    pub shared: bool,
    pub shared_follows: bool,
    pub last_play: Option<LastPlay>,
    /// 1.28: why the game has no shader stutter (SCSKiller's words); None for most games
    pub no_stutter: Option<String>,
    /// 1.28: the size of what the recorder kept
    pub recording_bytes: Option<u64>,
    pub recording_paused: bool,
    /// 1.28: pipelines the driver refused at the last compile
    pub warm_failed: Option<u64>,
    /// 1.28: the launch options SCSKiller would add (None: none needed)
    pub launch_line: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Status {
    pub version: String,
    pub gpu_name: String,
    pub driver: String,
    pub shared_hashes: bool,
    /// the version of the layout of `status --json` (1 when it does not say)
    pub schema: u64,
    pub games: Vec<Game>,
}

fn st(j: &J, k: &str) -> Option<String> {
    j.get(k)
        .and_then(J::as_str)
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(String::from)
}
fn un(j: &J, k: &str) -> Option<u64> {
    j.get(k)
        .and_then(|v| v.as_u64().or_else(|| v.as_f64().map(|f| f.max(0.0) as u64)))
}
fn fl(j: &J, k: &str) -> Option<f64> {
    j.get(k).and_then(J::as_f64)
}

/// Reads what `status --json` printed. An error says why it cannot be read (not JSON, or no `games`).
pub fn parse_status(text: &str) -> Result<Status, String> {
    let j: J = serde_json::from_str(text.trim()).map_err(|e| e.to_string())?;
    let games = j
        .get("games")
        .and_then(J::as_array)
        .ok_or_else(|| "no games".to_string())?;
    let gpu = j.get("gpu").cloned().unwrap_or(J::Null);
    let mut out = Status {
        version: st(&j, "version").unwrap_or_default(),
        gpu_name: st(&gpu, "name").unwrap_or_default(),
        driver: st(&gpu, "driver").unwrap_or_default(),
        schema: j.get("schema").and_then(J::as_u64).unwrap_or(1),
        shared_hashes: j
            .pointer("/settings/shared_hashes")
            .and_then(J::as_bool)
            .unwrap_or(false),
        games: Vec::new(),
    };
    for g in games {
        let Some(id) = st(g, "id") else { continue };
        let name = st(g, "name").unwrap_or_else(|| id.clone());
        let kind = match st(g, "status").as_deref() {
            Some("Unsupported") => Kind::Unsupported,
            Some("NeedsRecording") => Kind::NeedsRecording,
            Some("Ready") => Kind::Ready,
            Some("Warmed") => Kind::Warmed,
            Some("Stale") => Kind::Stale,
            Some("NeedsOfflineSession") => Kind::NeedsOfflineSession,
            Some("NeedsSteamStart") => Kind::NeedsSteamStart,
            _ => Kind::Other,
        };
        let last = g
            .get("last_play")
            .filter(|l| l.is_object())
            .map(|l| LastPlay {
                seconds: fl(l, "seconds").unwrap_or(0.0),
                requests: un(l, "requests").unwrap_or(0),
                from_library: un(l, "from_library").unwrap_or(0),
                cache_hits: un(l, "cache_hits").unwrap_or(0),
                compiles: un(l, "compiles").unwrap_or(0),
                worst_ms: fl(l, "worst_ms").unwrap_or(0.0),
                startup_compiles: un(l, "startup_compiles").unwrap_or(0),
            });
        out.games.push(Game {
            store: st(g, "store").unwrap_or_default(),
            kind,
            reason: st(g, "reason").unwrap_or_default(),
            anti_cheat: st(g, "anti_cheat"),
            engine: st(g, "engine"),
            api: st(g, "graphics_api"),
            known_stutter: st(g, "known_stutter"),
            middleware: g
                .get("middleware")
                .and_then(J::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|m| m.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default(),
            shaders: un(g, "shaders"),
            pipelines: un(g, "pipelines"),
            estimate_seconds: fl(g, "estimate_seconds"),
            estimate_bytes: un(g, "estimate_bytes"),
            cache_bytes: un(g, "cache_bytes"),
            warmed_at: st(g, "warmed_at"),
            warmed_driver: st(g, "warmed_driver"),
            warm_seconds: fl(g, "warm_seconds"),
            refused: st(g, "refused"),
            covered_percent: g.get("covered_percent").and_then(J::as_i64),
            new_pipelines: un(g, "new_pipelines"),
            recorder_installed: g
                .get("recorder_installed")
                .and_then(J::as_bool)
                .unwrap_or(false),
            recorder_off_why: st(g, "recorder_off_why"),
            recorded_pipelines: un(g, "recorded_pipelines"),
            shared: g.get("shared").and_then(J::as_bool).unwrap_or(false),
            shared_follows: g
                .get("shared_follows_settings")
                .and_then(J::as_bool)
                .unwrap_or(true),
            last_play: last,
            no_stutter: st(g, "no_stutter"),
            recording_bytes: un(g, "recording_bytes"),
            recording_paused: g
                .get("recording_paused")
                .and_then(J::as_bool)
                .unwrap_or(false),
            warm_failed: un(g, "warm_failed"),
            launch_line: st(g, "launch_line"),
            id,
            name,
        });
    }
    Ok(out)
}

/// One snapshot item of the queue (`null` counts are `None`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct QItem {
    pub game: String,
    pub stage: String,
    pub done: Option<u64>,
    pub total: Option<u64>,
    pub failed: Option<u64>,
    pub per_second: Option<f64>,
    pub eta_seconds: Option<f64>,
    /// why it waits or does not go on, in SCSKiller's words
    pub note: Option<String>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    Queue { running: bool, items: Vec<QItem> },
    Error(String),
    Idle,
}

/// One line of `queue --json`; `None` for a line that is none of the three events.
pub fn parse_queue_line(text: &str) -> Option<Line> {
    let j: J = serde_json::from_str(text.trim()).ok()?;
    match j.get("event")?.as_str()? {
        "idle" => Some(Line::Idle),
        "error" => Some(Line::Error(st(&j, "message").unwrap_or_default())),
        "queue" => Some(Line::Queue {
            running: j.get("running").and_then(J::as_bool).unwrap_or(false),
            items: j
                .get("items")
                .and_then(J::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|i| {
                            Some(QItem {
                                game: st(i, "game")?,
                                stage: st(i, "stage").unwrap_or_default(),
                                done: un(i, "done"),
                                total: un(i, "total"),
                                failed: un(i, "failed"),
                                per_second: fl(i, "per_second"),
                                eta_seconds: fl(i, "eta_seconds"),
                                note: st(i, "note"),
                                error: st(i, "error"),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default(),
        }),
        _ => None,
    }
}

/// The stages are the words of SCSKiller's `QueueStage` (src/SCSKiller.Core/Contracts.cs): Waiting, Indexing, Planning,
/// Materializing, Warming, Merging, Paused, Done, Failed, Stopped, Saving, Finishing.
impl QItem {
    pub fn waiting(&self) -> bool {
        self.stage == "Waiting"
    }
    /// it stands still; the queue says `running` all the same
    pub fn paused(&self) -> bool {
        self.stage == "Paused"
    }
    /// The user paused it. When SCSKiller stands still on its own account (the game itself runs, the disk is full), a note
    /// says why, and "resume" would change nothing.
    pub fn held(&self) -> bool {
        self.paused() && self.note.is_none()
    }
    /// SCSKiller's own reason to stand still, as a sentence and without the process ids it adds
    pub fn why(&self) -> Option<String> {
        let t = self.note.as_deref().filter(|_| self.paused())?;
        let t = t.split(" (process ").next()?;
        let mut rest = t.chars();
        let first = rest.next()?;
        Some(format!("{}{}.", first.to_uppercase(), rest.as_str()))
    }
    pub fn failed(&self) -> bool {
        self.error.is_some() || self.stage == "Failed"
    }
    /// SCSKiller's own reason why it failed, as a sentence; "" when it gives none
    pub fn reason(&self) -> String {
        let t = self.error.as_deref().unwrap_or_default().trim();
        let t = t.strip_prefix("not ready: ").unwrap_or(t);
        let mut rest = t.chars();
        let Some(first) = rest.next() else {
            return String::new();
        };
        let end = if t.ends_with(['.', '!', '?']) {
            ""
        } else {
            "."
        };
        format!("{}{}{end}", first.to_uppercase(), rest.as_str())
    }
    /// over, but not done: it stays in the list
    pub fn stopped(&self) -> bool {
        self.stage == "Stopped"
    }
    pub fn finished(&self) -> bool {
        matches!(self.stage.as_str(), "Done" | "Failed" | "Stopped")
    }
    pub fn working(&self) -> bool {
        !self.waiting() && !self.finished()
    }
    /// 0..1, or `None` when the size of the job is not known
    pub fn fraction(&self) -> Option<f32> {
        match (self.done, self.total) {
            (Some(d), Some(t)) if t > 0 => Some((d as f32 / t as f32).clamp(0.0, 1.0)),
            _ => None,
        }
    }
}

/// Whether the user holds the queue; `was`: before this line. A pause of theirs may hide behind a reason of SCSKiller's own.
pub fn user_holds(was: bool, items: &[QItem]) -> bool {
    items.iter().any(|i| i.held() || was && i.paused())
}

/// How far a game the user asked for has come
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ask {
    /// the queue's process is ending: the next one gets it
    Kept,
    /// SCSKiller was told and does not list it yet: it takes seconds to start
    Told,
    Listed,
}

/// A line of the queue against what the user asked for; true when "start" has to be said once more. A game that was taken
/// out at work and added again before SCSKiller had wound it down gets the old run's "Stopped", and would stay there.
/// Until the game is listed anew, the line tells of an earlier run of it: it was on its way when the game was taken out
/// (`dropped`), the game came to its end before, or the process that says it is ending.
pub fn asked(
    items: &mut [QItem],
    asked: &mut Vec<(String, Ask)>,
    dropped: &HashSet<String>,
) -> bool {
    let mut again = false;
    asked.retain_mut(|(id, ask)| {
        let Some(i) = items.iter_mut().find(|i| i.game == *id) else {
            return *ask != Ask::Listed;
        };
        let earlier = dropped.contains(id) || *ask == Ask::Told && i.finished();
        if earlier || *ask == Ask::Kept {
            return true;
        }
        *ask = Ask::Listed;
        if i.stopped() {
            i.stage = "Waiting".into();
            again = true;
            return false;
        }
        !i.finished()
    });
    again
}

/// Who came to an end between two lines of the queue, and why when it failed. A stopped game and one the user took out
/// (`dropped`) are not among them; a line that was on its way may still list such a game, so its mark goes with the game.
pub fn ended(
    old: &[QItem],
    now: &[QItem],
    dropped: &mut HashSet<String>,
) -> Vec<(String, Option<String>)> {
    let listed = |id: &str| now.iter().any(|i| i.game == id);
    let before = |id: &str| old.iter().any(|o| o.game == id && o.finished());
    let l = old
        .iter()
        .filter(|o| o.working() && !listed(&o.game))
        .chain((now.iter()).filter(|i| i.finished() && !before(&i.game)))
        .filter(|i| !i.stopped() && !dropped.contains(&i.game))
        .map(|i| (i.game.clone(), i.failed().then(|| i.reason())))
        .collect();
    dropped.retain(|id| listed(id));
    l
}

// ---- words

/// 405884 -> "405,884"
pub fn thousands(n: u64) -> String {
    let d = n.to_string();
    let mut out = String::new();
    for (i, c) in d.chars().enumerate() {
        if i > 0 && (d.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// "6.7 GB", "212 MB", "40 KB"
pub fn bytes_text(b: u64) -> String {
    let (kb, mb, gb) = (1024f64, 1024f64 * 1024.0, 1024f64 * 1024.0 * 1024.0);
    let f = b as f64;
    if f >= gb {
        format!("{:.1} GB", f / gb)
    } else if f >= mb {
        format!("{:.0} MB", f / mb)
    } else {
        format!("{:.0} KB", (f / kb).max(1.0))
    }
}

/// "under a minute", "about 3 s", "about 29 min", "about 1 h 20 min"
pub fn span_text(secs: f64) -> String {
    if secs < 1.0 {
        "under a minute".into()
    } else if secs < 60.0 {
        format!("about {} s", secs.floor() as u64)
    } else {
        // rounded to whole minutes once, then split into hours and minutes
        let m = (secs / 60.0).round() as u64;
        format!("about {}", hours_minutes(m))
    }
}

/// 45 -> "45 min", 60 -> "1 h", 125 -> "2 h 5 min"
fn hours_minutes(m: u64) -> String {
    match (m / 60, m % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, r) => format!("{h} h {r} min"),
    }
}

/// "17 min", "49 s": a span that already happened
pub fn took_text(secs: f64) -> String {
    if secs < 60.0 {
        format!("{} s", secs.round().max(1.0) as u64)
    } else {
        hours_minutes((secs / 60.0).round() as u64)
    }
}

/// "under 1 a second", "2.4 a second", "1,240 a second"
pub fn speed_text(per_second: f64) -> String {
    if per_second < 1.0 {
        "under 1 a second".into()
    } else if per_second < 10.0 {
        format!("{:.1} a second", per_second)
    } else {
        format!("{} a second", thousands(per_second.round() as u64))
    }
}

/// the note under the Last play figure
pub fn last_play_note(l: &LastPlay) -> String {
    if l.compiles == 0 {
        "no compiles".into()
    } else {
        format!("{} compiled live", thousands(l.compiles))
    }
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// "2026-12-18T01:41:06+00:00" -> "Dec 18" (with the year when it is not this one)
pub fn date_text(iso: &str, this_year: i32) -> String {
    let d = iso.get(..10).unwrap_or("");
    let mut p = d.split('-');
    let (y, m, day) = (p.next(), p.next(), p.next());
    match (
        y.and_then(|y| y.parse::<i32>().ok()),
        m.and_then(|m| m.parse::<usize>().ok()),
        day.and_then(|d| d.parse::<u32>().ok()),
    ) {
        (Some(y), Some(m), Some(day)) if (1..=12).contains(&m) => {
            if y == this_year {
                format!("{} {}", MONTHS[m - 1], day)
            } else {
                format!("{} {}, {}", MONTHS[m - 1], day, y)
            }
        }
        _ => String::new(),
    }
}

/// "RTX 5070 Ti" from "NVIDIA GeForce RTX 5070 Ti"
pub fn gpu_short(name: &str) -> String {
    let mut n = name.trim();
    for p in [
        "NVIDIA ",
        "GeForce ",
        "AMD ",
        "Radeon ",
        "Intel(R) ",
        "Intel ",
    ] {
        if let Some(r) = n.strip_prefix(p) {
            n = r.trim_start();
        }
    }
    // "Radeon RX 7900" keeps its family: only the vendor goes when the name is then too short
    if n.is_empty() {
        name.trim().to_string()
    } else {
        n.to_string()
    }
}

/// "DirectX 12" for "D3D12", and so on
pub fn api_name(api: &str) -> String {
    match api.trim() {
        "D3D12" => "DirectX 12".into(),
        "D3D11" => "DirectX 11".into(),
        "D3D11 or D3D12" | "D3D12 or D3D11" => "DirectX 11 or 12".into(),
        "D3D10" => "DirectX 10".into(),
        "D3D9" => "DirectX 9".into(),
        o => o.replace("D3D", "DirectX "),
    }
}

/// The engine without SCSKiller's internals: None for a game with no named engine ("Carved").
pub fn engine_name(engine: &str) -> Option<String> {
    let mut e = engine.trim().replace(" (guessed)", "");
    for junk in [" DXIL", " DXBC", " DX12", " DX11", " ndshader", " PAK"] {
        if let Some(i) = e.find(junk) {
            e.truncate(i);
        }
    }
    // "RE Engine PAK 4.1" -> "RE Engine"
    let e = e.trim();
    if e.is_empty() || e == "Carved" || e.starts_with("Carved ") {
        return None;
    }
    Some(match e {
        "Naughty Dog" => "Naughty Dog engine".to_string(),
        o => o.to_string(),
    })
}

/// The tag of a stutter level: "Known to stutter: severe"
pub fn stutter_text(level: &str) -> String {
    format!("Known to stutter: {}", level.to_lowercase())
}

/// Whether a stale game is stale because the driver changed
pub fn driver_changed(g: &Game) -> bool {
    g.kind == Kind::Stale && g.reason.to_lowercase().starts_with("driver changed")
}

/// The driver a "driver changed: 615.78.08 -> 620.85.02" reason moved to
pub fn driver_after(g: &Game) -> Option<String> {
    let (_, to) = g.reason.split_once("->")?;
    let to = to.trim();
    (!to.is_empty()).then(|| to.split_whitespace().next().unwrap_or(to).to_string())
}

/// (order, head) of the section a game stands in
pub fn section(k: Kind) -> (u8, &'static str) {
    match k {
        Kind::Stale | Kind::Ready => (0, "TO COMPILE"),
        Kind::Warmed => (1, "WARMED"),
        Kind::NeedsRecording => (2, "NEEDS A RECORDING"),
        Kind::NeedsOfflineSession | Kind::NeedsSteamStart => (3, "NEEDS YOU"),
        Kind::Unsupported | Kind::Other => (4, "CAN'T COMPILE"),
    }
}

/// The dot in front of the name
pub fn dot(k: Kind) -> &'static str {
    match k {
        Kind::Stale => "stale",
        Kind::Ready => "ready",
        Kind::Warmed => "warm",
        Kind::NeedsRecording | Kind::NeedsOfflineSession | Kind::NeedsSteamStart => "record",
        Kind::Unsupported | Kind::Other => "blocked",
    }
}

/// The small words on the right of a row
pub fn side_text(g: &Game) -> String {
    match g.kind {
        Kind::Warmed => g
            .covered_percent
            .map(|p| format!("{p}%"))
            .unwrap_or_else(|| "warmed".into()),
        Kind::Ready => "ready".into(),
        Kind::Stale if driver_changed(g) => "new driver".into(),
        Kind::Stale => "new shaders".into(),
        Kind::NeedsRecording => "play 5 min".into(),
        Kind::NeedsOfflineSession => "go online once".into(),
        Kind::NeedsSteamStart => "start Steam".into(),
        Kind::Unsupported if g.anti_cheat.is_some() => "anti-cheat".into(),
        Kind::Unsupported | Kind::Other => "not yet".into(),
    }
}

/// The words of Y on the games tab
pub fn compile_text(k: Kind) -> &'static str {
    match k {
        Kind::Ready => "Compile",
        Kind::Warmed => "Compile again",
        Kind::Stale => "Compile the new ones",
        _ => "",
    }
}

/// The paragraph about the game: how the last play went, or why nothing can be done
pub fn paragraph(g: &Game) -> String {
    match (&g.last_play, g.kind) {
        (Some(l), Kind::Warmed | Kind::Stale | Kind::Ready) if l.requests > 0 => {
            let mut s = format!(
                "Last time you played ({}): {} pipelines came from the game's own library and {} from the cache.",
                took_text(l.seconds),
                thousands(l.from_library),
                thousands(l.cache_hits)
            );
            if l.compiles == 0 {
                s.push_str(" None had to compile while you played.");
            } else {
                s.push_str(&format!(
                    " {} had to compile while you played; the slowest took {} ms.",
                    thousands(l.compiles),
                    l.worst_ms.round() as u64
                ));
            }
            s
        }
        (_, Kind::NeedsRecording) => {
            "Turn on Record while I play, then play for about 5 minutes. After that SCSKiller knows what this game needs.".into()
        }
        (_, Kind::NeedsOfflineSession) => {
            "Start the game once with a connection so its files are complete, then come back here.".into()
        }
        (_, Kind::NeedsSteamStart) => {
            "Start Steam once so it has the game's shader download, then come back here.".into()
        }
        (_, Kind::Unsupported | Kind::Other) => match &g.anti_cheat {
            Some(a) => format!("Its anti-cheat ({a}) keeps SCSKiller out, so this game cannot be compiled."),
            None => "SCSKiller cannot read this game's shaders yet.".into(),
        },
        (_, Kind::Stale) => stale_text(g),
        (_, Kind::Ready) => "Nothing is compiled for this game yet.".into(),
        (_, Kind::Warmed) => String::new(),
    }
}

/// Why a stale game is stale, in a sentence
pub fn stale_text(g: &Game) -> String {
    if driver_changed(g) {
        "The graphics driver changed, so the old shaders are of no use. The game would stutter until they are compiled again.".into()
    } else if let Some(n) = g.new_pipelines {
        format!(
            "SCSKiller can now compile {} more {} for this game.",
            thousands(n),
            if n == 1 { "pipeline" } else { "pipelines" }
        )
    } else {
        "There is more to compile for this game than last time.".into()
    }
}

/// "The last compile failed. Steam names no Proton for it: start it once from Steam."
pub fn failed_text(why: &str) -> String {
    format!("The last compile failed. {why}").trim_end().into()
}

/// "16 were refused by the driver: the game builds those itself if it needs them."
pub fn refused_note(g: &Game) -> String {
    match g.refused.as_deref() {
        Some(r) => {
            // SCSKiller says "16 refused by the driver ..." in its own words: only the number is kept
            let n: String = r
                .chars()
                .skip_while(|c| !c.is_ascii_digit())
                .take_while(|c| c.is_ascii_digit() || *c == ',')
                .collect();
            if n.is_empty() {
                String::new()
            } else {
                let one = n.replace(',', "") == "1";
                format!(
                    "{n} {} refused by the driver: the game builds {} itself if it needs {}.",
                    if one { "was" } else { "were" },
                    if one { "that" } else { "those" },
                    if one { "it" } else { "them" }
                )
            }
        }
        None => String::new(),
    }
}

/// The recorder's switch value and detail, and whether A can change it
pub fn recorder_row(g: &Game) -> (String, String, bool) {
    if g.recorder_installed {
        let d = match g.recorded_pipelines {
            Some(n) if n > 0 => format!("{} pipelines recorded", thousands(n)),
            _ => String::new(),
        };
        ("On".into(), d, true)
    } else if let Some(why) = &g.recorder_off_why {
        (
            "Off".into(),
            short_why(why),
            !why.to_lowercase().contains("nothing to record"),
        )
    } else {
        ("Off".into(), String::new(), true)
    }
}

/// A long sentence of SCSKiller cut to its first sentence, at about 48 characters
pub fn short_why(why: &str) -> String {
    // up to the end of the first sentence ("d3d12.dll" is not one)
    let end = why
        .find(". ")
        .or_else(|| why.find(": "))
        .unwrap_or(why.len());
    let first = why[..end].trim().trim_end_matches('.');
    let mut t: String = first.chars().take(48).collect();
    if first.chars().count() > 48 {
        t.push('\u{2026}');
    }
    t
}

/// "Follows Settings" | "On" | "Off"
pub fn shared_value(g: &Game) -> &'static str {
    if g.shared_follows {
        "Follows Settings"
    } else if g.shared {
        "On"
    } else {
        "Off"
    }
}

/// The next choice of the shared hashes of a game, as `shared <id> <word>` takes it
pub fn shared_next(g: &Game) -> &'static str {
    if g.shared_follows {
        "on"
    } else if g.shared {
        "off"
    } else {
        "follow"
    }
}

/// The choice before the one a game has (Left on the row): the cycle of `shared_next` the other way round
pub fn shared_prev(g: &Game) -> &'static str {
    if g.shared_follows {
        "off"
    } else if g.shared {
        "follow"
    } else {
        "on"
    }
}

/// "5 games" / "1 game"
pub fn games_count(n: usize) -> String {
    if n == 1 {
        "1 game".into()
    } else {
        format!("{n} games")
    }
}

/// The blade's line when no game is waiting and the driver did not change: "Everything is compiled" only when every
/// game that can compile is warmed, else what is left to say
pub fn compiled_line(kinds: &[Kind]) -> String {
    let can = kinds
        .iter()
        .filter(|k| matches!(k, Kind::Stale | Kind::Ready))
        .count();
    if can > 0 {
        return format!("{} can compile", games_count(can));
    }
    let needs = kinds
        .iter()
        .filter(|k| {
            matches!(
                k,
                Kind::NeedsRecording | Kind::NeedsOfflineSession | Kind::NeedsSteamStart
            )
        })
        .count();
    let warmed = kinds.iter().filter(|k| **k == Kind::Warmed).count();
    if needs > 0 {
        let what = if kinds.iter().any(|k| *k == Kind::NeedsRecording) {
            "needs a recording"
        } else {
            "needs you"
        };
        let what = if needs == 1 {
            what.to_string()
        } else {
            what.replace("needs", "need")
        };
        let n = if needs == 1 {
            "1".to_string()
        } else {
            needs.to_string()
        };
        return if warmed > 0 {
            format!("All compiled \u{b7} {n} {what}")
        } else {
            format!("{n} {what}")
        };
    }
    if warmed == 0 {
        return "Nothing to compile".into();
    }
    "Everything is compiled".into()
}

/// The number of the local day: the day changes at local midnight
pub fn day_number(unix: i64, utc_offset: i64) -> i64 {
    (unix + utc_offset).div_euclid(86_400)
}

/// "about 2 min left"
pub fn left_text(secs: f64) -> String {
    format!("{} left", span_text(secs))
}

/// The year of a time in seconds since 1970 (for `date_text`)
pub fn year_of(unix: i64) -> i32 {
    civil(unix.div_euclid(86_400)).0
}

/// "steam" -> "Steam"
pub fn store_label(store: &str) -> String {
    match store.trim().to_lowercase().as_str() {
        "" => String::new(),
        "steam" | "steam-shortcut" => "Steam".into(),
        "gog" => "GOG".into(),
        "epic" | "egs" => "Epic".into(),
        "lutris" => "Lutris".into(),
        "ea" | "origin" => "EA".into(),
        "ubisoft" | "uplay" => "Ubisoft".into(),
        o => {
            let mut c = o.chars();
            c.next()
                .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_default()
        }
    }
}

/// The percent of a play that needed no compile
pub fn cached_percent(l: &LastPlay) -> Option<u64> {
    (l.requests > 0).then(|| l.requests.saturating_sub(l.compiles) * 100 / l.requests)
}

// ---- 1.28, stage 2: what `game <id> --json` adds to a status row

/// `stutter`: what is known of the game's stutter
#[derive(Clone, Debug, Default)]
pub struct Stutter {
    pub severity: String,
    pub reason: String,
    pub source: Option<String>,
    pub source_is_url: bool,
    pub date: Option<String>,
}

/// One row of `sources`: where the game's shaders come from
#[derive(Clone, Debug, Default)]
pub struct SourceRow {
    pub id: String,
    pub label: String,
    pub count: u64,
    pub note: Option<String>,
}

/// One entry of `settings`
#[derive(Clone, Debug, Default)]
pub struct Setting {
    pub key: String,
    pub label: String,
    pub value: String,
    /// what applies now: "true" | "false" for a switch, a word for a choice, None when SCSKiller does not say
    pub effective: Option<String>,
    pub choices: Vec<String>,
    pub choice_labels: Vec<String>,
    pub can_change: bool,
    pub why_not: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Hitch {
    pub at_ms: f64,
    pub ms: f64,
    pub cause: String,
    pub in_play: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Creates {
    pub play_hits: u64,
    pub play_compiles: u64,
    pub startup_compiles: u64,
    /// from the pipeline library the game keeps itself, in the whole play
    pub library: u64,
    /// ray tracing pipelines (state objects) while playing: these two are in none of the counts above
    pub rt_ready: u64,
    pub rt_compiles: u64,
    pub ready_share: Option<f64>,
}

/// The frame times of one play
#[derive(Clone, Debug, Default)]
pub struct Frames {
    pub launch_unix_ms: i64,
    pub verdict: String,
    pub no_play: bool,
    pub duration_ms: f64,
    pub startup_ms: f64,
    pub low1pct_fps: f64,
    pub avg_fps: f64,
    pub peaks: Vec<f32>,
    pub hitches: Vec<Hitch>,
    pub creates: Option<Creates>,
}

/// SCSKiller's `frames_note` for a session it kept nothing of
pub const NO_RECORD: &str = "no record of that session";

/// One kept session
#[derive(Clone, Debug, Default)]
pub struct SessionRow {
    pub launch_unix_ms: i64,
    pub duration_s: f64,
    pub stutters: u64,
    pub has_frames: bool,
    pub current: bool,
    /// its frame times, so that turning to it needs no read; None from a SCSKiller that only answers `--session`
    pub frames: Option<Frames>,
}

/// What `game <id> --json` says beyond the status row
#[derive(Clone, Debug, Default)]
pub struct GameDetail {
    pub stutter: Option<Stutter>,
    pub sources: Vec<SourceRow>,
    pub settings: Vec<Setting>,
    pub frames: Option<Frames>,
    pub frames_note: Option<String>,
    pub sessions: Vec<SessionRow>,
}

fn bo(j: &J, k: &str) -> Option<bool> {
    j.get(k).and_then(J::as_bool)
}
fn list<'a>(j: &'a J, k: &str) -> &'a [J] {
    j.get(k).and_then(J::as_array).map_or(&[], Vec::as_slice)
}
fn words(j: &J, k: &str) -> Vec<String> {
    list(j, k)
        .iter()
        .filter_map(|v| v.as_str().map(String::from))
        .collect()
}

fn parse_setting(j: &J) -> Option<Setting> {
    Some(Setting {
        key: st(j, "key")?,
        label: st(j, "label").unwrap_or_default(),
        value: j.get("value").and_then(|v| {
            v.as_str()
                .map(String::from)
                .or_else(|| v.as_f64().map(|f| f.to_string()))
        })?,
        effective: match j.get("effective") {
            Some(J::Bool(b)) => Some(b.to_string()),
            Some(J::String(t)) if !t.trim().is_empty() => Some(t.trim().to_string()),
            _ => None,
        },
        choices: words(j, "choices"),
        choice_labels: words(j, "choice_labels"),
        can_change: bo(j, "can_change").unwrap_or(false),
        why_not: st(j, "why_not"),
    })
}

fn parse_frames(j: &J) -> Option<Frames> {
    if !j.is_object() {
        return None;
    }
    Some(Frames {
        launch_unix_ms: j.get("launch_unix_ms").and_then(J::as_i64).unwrap_or(0),
        verdict: st(j, "verdict").unwrap_or_default(),
        no_play: bo(j, "no_play").unwrap_or(false),
        duration_ms: fl(j, "duration_ms").unwrap_or(0.0),
        startup_ms: fl(j, "startup_ms").unwrap_or(0.0),
        low1pct_fps: fl(j, "low1pct_fps").unwrap_or(0.0),
        avg_fps: fl(j, "avg_fps").unwrap_or(0.0),
        peaks: list(j, "peaks")
            .iter()
            .map(|v| v.as_f64().unwrap_or(0.0) as f32)
            .collect(),
        hitches: list(j, "hitches")
            .iter()
            .map(|h| Hitch {
                at_ms: fl(h, "at_ms").unwrap_or(0.0),
                ms: fl(h, "ms").unwrap_or(0.0),
                cause: st(h, "cause").unwrap_or_default(),
                in_play: bo(h, "in_play").unwrap_or(false),
            })
            .collect(),
        creates: j.get("creates").filter(|c| c.is_object()).map(|c| Creates {
            play_hits: un(c, "play_hits").unwrap_or(0),
            play_compiles: un(c, "play_compiles").unwrap_or(0),
            startup_compiles: un(c, "startup_compiles").unwrap_or(0),
            library: un(c, "library").unwrap_or(0),
            rt_ready: un(c, "state_objects_ready").unwrap_or(0),
            rt_compiles: un(c, "state_objects_compiled").unwrap_or(0),
            ready_share: fl(c, "ready_share"),
        }),
    })
}

/// Reads what `game <id> --json` printed (`{schema, version, game: {...}}`). Null and missing parts are fine; an error says why it
/// cannot be read (not JSON, or no `game`).
pub fn parse_game(text: &str) -> Result<GameDetail, String> {
    let j: J = serde_json::from_str(text.trim()).map_err(|e| e.to_string())?;
    let g = j
        .get("game")
        .filter(|g| g.is_object())
        .ok_or("no game in the answer")?;
    Ok(GameDetail {
        stutter: g.get("stutter").filter(|s| s.is_object()).map(|s| Stutter {
            severity: st(s, "severity").unwrap_or_default(),
            reason: st(s, "reason").unwrap_or_default(),
            source: st(s, "source"),
            source_is_url: bo(s, "source_is_url").unwrap_or(false),
            date: st(s, "date"),
        }),
        sources: list(g, "sources")
            .iter()
            .filter_map(|r| {
                Some(SourceRow {
                    id: st(r, "id")?,
                    label: st(r, "label").unwrap_or_default(),
                    count: un(r, "count").unwrap_or(0),
                    note: st(r, "note"),
                })
            })
            .collect(),
        settings: list(g, "settings")
            .iter()
            .filter_map(parse_setting)
            .collect(),
        frames: g.get("frames").and_then(parse_frames),
        frames_note: st(g, "frames_note"),
        sessions: list(g, "sessions")
            .iter()
            .map(|s| SessionRow {
                launch_unix_ms: s.get("launch_unix_ms").and_then(J::as_i64).unwrap_or(0),
                duration_s: fl(s, "duration_s").unwrap_or(0.0),
                stutters: un(s, "stutters").unwrap_or(0),
                has_frames: bo(s, "has_frames").unwrap_or(false),
                current: bo(s, "current").unwrap_or(false),
                frames: s.get("frames").and_then(parse_frames),
            })
            .collect(),
    })
}

impl GameDetail {
    /// Puts the play of session row `at` on the page. The answer is the launch to ask `--session` for when its frame
    /// times did not come with the row (an older SCSKiller); until they do the page has none, so that the play
    /// before does not stay under the new pill.
    pub fn turn_to(&mut self, at: usize) -> Option<i64> {
        let row = self.sessions.get(at)?;
        self.frames = row.frames.clone().filter(|_| row.has_frames);
        self.frames_note = (!row.has_frames).then(|| NO_RECORD.to_string());
        (row.has_frames && self.frames.is_none()).then_some(row.launch_unix_ms)
    }

    /// The session on the page when it is not the last play, which is what the status row tells about
    pub fn earlier(&self, shown: i32) -> Option<&SessionRow> {
        let row = self.sessions.get(shown.max(0) as usize)?;
        let last = shown <= 0 && !self.sessions.iter().any(|x| x.current);
        (!row.current && !last).then_some(row)
    }
}

/// The answer of `game <id> set <key> <value> --json`: the settings as they are now, or the words of a refusal
pub fn parse_set(text: &str) -> Result<Vec<Setting>, String> {
    let j: J = serde_json::from_str(text.trim()).map_err(|e| e.to_string())?;
    match j.get("event").and_then(J::as_str) {
        Some("set") => Ok(list(&j, "settings")
            .iter()
            .filter_map(parse_setting)
            .collect()),
        Some("error") => Err(st(&j, "message").unwrap_or_else(|| "SCSKiller refused.".into())),
        _ => Err("SCSKiller answered something this console does not know.".into()),
    }
}

/// (year, month 1-12, day) of a day number since 1970
fn civil(days: i64) -> (i32, usize, u32) {
    // civil-from-days (Howard Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    ((yoe + era * 400 + i64::from(m <= 2)) as i32, m as usize, d)
}

/// ("Dec 18", seconds into the local day) for a time, with the year when it is not this one; `utc_offset` seconds east
fn day_text(unix: i64, utc_offset: i64, this_year: i32) -> (String, i64) {
    let local = unix + utc_offset;
    let (y, m, d) = civil(local.div_euclid(86_400));
    let t = if y == this_year {
        format!("{} {}", MONTHS[m - 1], d)
    } else {
        format!("{} {}, {}", MONTHS[m - 1], d, y)
    };
    (t, local.rem_euclid(86_400))
}

/// "Dec 18, 2:00 AM": the side of the Last play head and the start of a session's pill (the 12-hour clock, as the
/// console's own clock)
pub fn clock_text(unix: i64, utc_offset: i64, this_year: i32) -> String {
    let (day, secs) = day_text(unix, utc_offset, this_year);
    let (h, m) = (secs / 3600, secs % 3600 / 60);
    let (h12, ap) = match h {
        0 => (12, "AM"),
        1..=11 => (h, "AM"),
        12 => (12, "PM"),
        _ => (h - 12, "PM"),
    };
    format!("{day}, {h12}:{m:02} {ap}")
}

/// "no stutter" | "1 stutter" | "3 stutters"
pub fn stutter_count(n: u64) -> String {
    match n {
        0 => "no stutter".into(),
        1 => "1 stutter".into(),
        n => format!("{n} stutters"),
    }
}

/// "Dec 18, 2:00 AM · 4 min · no stutter"
pub fn session_line(s: &SessionRow, utc_offset: i64, this_year: i32) -> String {
    format!(
        "{} \u{b7} {} \u{b7} {}",
        clock_text(s.launch_unix_ms.div_euclid(1000), utc_offset, this_year),
        took_text(s.duration_s),
        stutter_count(s.stutters)
    )
}

/// The words of one row of "where the shaders come from": (label, value, note)
pub fn source_row(r: &SourceRow) -> (String, String, String) {
    let label = match r.id.as_str() {
        "plan" => "In the plan",
        "recorded" | "from_play" => "Your play recordings",
        "steam_download" => "Steam\u{2019}s shader download",
        "generated" => "Built from the game\u{2019}s files",
        "upscaler" => "Upscaler pipelines",
        "variants" => "Other texture filtering",
        "d3d11" => "DirectX 11 shaders",
        "rt_libraries" => "Ray tracing libraries",
        "rt_inline" => "Inline ray tracing",
        "community" => "Community recording",
        "official" => "Official recording",
        "left_out" => "Left out",
        _ => r.label.as_str(),
    };
    let count = thousands(r.count);
    let value = if r.id == "plan" {
        format!("{count} pipelines")
    } else {
        count
    };
    // SCSKiller writes its note in brackets; the long sentence of "left out" is a note of its own that the card has no room for
    let note = if r.id == "left_out" {
        String::new()
    } else {
        r.note
            .as_deref()
            .unwrap_or("")
            .trim()
            .trim_matches(['(', ')'])
            .to_string()
    };
    (label.to_string(), value, note)
}

/// The sentence of the known stutter, for a game with nothing recorded to show
pub fn stutter_note(s: &Stutter, this_year: i32) -> String {
    let reason = s.reason.trim().trim_end_matches('.');
    if reason.is_empty() {
        return String::new();
    }
    let who = match (&s.source, s.source_is_url) {
        (Some(src), true) => {
            let host = src.split("://").nth(1).unwrap_or(src);
            let host = host.split(['/', '?', '#']).next().unwrap_or(host);
            Some(host.strip_prefix("www.").unwrap_or(host).to_string())
        }
        (Some(src), false) => Some(src.clone()),
        _ => None,
    };
    let when = s
        .date
        .as_deref()
        .map(|d| date_text(d, this_year))
        .filter(|d| !d.is_empty());
    let tail = match (who, when) {
        (Some(a), Some(b)) => format!(" ({a}, {b})"),
        (Some(a), None) => format!(" ({a})"),
        (None, Some(b)) => format!(" ({b})"),
        _ => String::new(),
    };
    format!("SCSKiller says: {reason}.{tail}")
}

/// The chart of one play: the line and its area in a 1000 x 240 box, the ticks of the two axes and the marks
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChartWords {
    pub line: String,
    pub area: String,
    pub ymax: f64,
    /// (0 to 1 from the bottom, text)
    pub y_ticks: Vec<(f64, String)>,
    /// (0 to 1 from the left, text)
    pub x_ticks: Vec<(f64, String)>,
    /// (at, y, kind, width)
    pub marks: Vec<(f64, f64, &'static str, f64)>,
}

fn loading_cause(c: &str) -> bool {
    matches!(c, "loading" | "loading_shaders")
}

/// The top of the chart in ms: a bit over the 99th percentile of the frames of the play itself, in steps of 50 ms, 100 to 400
pub fn chart_ymax(f: &Frames) -> f64 {
    let n = f.peaks.len();
    let from = if f.duration_ms > 0.0 {
        ((f.startup_ms / f.duration_ms).clamp(0.0, 1.0) * n as f64).floor() as usize
    } else {
        0
    };
    let mut play: Vec<f32> = f.peaks.get(from..).unwrap_or(&[]).to_vec();
    if play.is_empty() {
        play = f.peaks.clone();
    }
    if play.is_empty() {
        return 100.0;
    }
    play.sort_by(|a, b| a.total_cmp(b));
    let p99 = f64::from(play[((play.len() - 1) as f64 * 0.99).round() as usize]);
    ((p99 * 1.25 / 50.0).ceil() * 50.0).clamp(100.0, 400.0)
}

/// None when there is nothing to draw (fewer than two peaks, or no length)
pub fn chart(f: &Frames) -> Option<ChartWords> {
    let n = f.peaks.len();
    if n < 2 || f.duration_ms <= 0.0 {
        return None;
    }
    let ymax = chart_ymax(f);
    let y_of = |ms: f64| 240.0 - ms.clamp(0.0, ymax) / ymax * 240.0;
    let mut line = String::new();
    for (i, p) in f.peaks.iter().enumerate() {
        let x = i as f64 / (n - 1) as f64 * 1000.0;
        line += &format!(
            "{} {x:.1} {:.1} ",
            if i == 0 { "M" } else { "L" },
            y_of(f64::from(*p))
        );
    }
    let line = line.trim_end().to_string();
    let area = format!("{line} L 1000.0 240.0 L 0.0 240.0 Z");
    let mut marks = Vec::new();
    // the start-up band, then the slow frames
    if f.startup_ms > 0.0 {
        marks.push((
            0.0,
            0.0,
            "loading",
            (f.startup_ms / f.duration_ms).clamp(0.0, 1.0),
        ));
    }
    for h in &f.hitches {
        let at = (h.at_ms / f.duration_ms).clamp(0.0, 1.0);
        if h.in_play {
            let i = ((at * n as f64).floor() as usize).min(n - 1);
            let ms = f64::from(f.peaks[i]).max(h.ms);
            let kind = if matches!(h.cause.as_str(), "shader" | "loading_shaders") {
                "compile"
            } else {
                "hitch"
            };
            // a dot on the very top would be cut in half
            marks.push((at, (1.0 - y_of(ms) / 240.0).min(0.94), kind, 0.0));
        } else if loading_cause(&h.cause) {
            marks.push((at, 0.0, "loading", (h.ms / f.duration_ms).clamp(0.004, 1.0)));
        }
    }
    let mut y_ticks = vec![(50.0 / ymax, "50 ms".to_string())];
    if ymax >= 200.0 {
        y_ticks.push((100.0 / ymax, "100 ms".to_string()));
    }
    // the top of the scale, so clamped peaks have a number to read against
    y_ticks.push((1.0, format!("{} ms", ymax.round() as u64)));
    Some(ChartWords {
        line,
        area,
        ymax,
        y_ticks,
        x_ticks: vec![(0.0, "0".into()), (1.0, took_text(f.duration_ms / 1000.0))],
        marks,
    })
}

/// The four figures under the chart: (label, value, note). `worst_ms` is the slowest compile of the play, from the status row.
pub fn last_cards(f: &Frames, worst_ms: Option<f64>) -> Vec<(String, String, String)> {
    let slow = f.hitches.iter().filter(|h| loading_cause(&h.cause)).count();
    let loading = match slow {
        0 => "none".to_string(),
        1 => "1 slow frame".to_string(),
        n => format!("{n} slow frames"),
    };
    let c = f.creates.as_ref();
    let dash = || "\u{2014}".to_string();
    let compiles = c.map_or_else(dash, |c| thousands(c.play_compiles));
    let start = c.map_or(0, |c| c.startup_compiles);
    // where the pipelines came from: a game with a library of its own asks the driver's cache for next to nothing
    let source = match c {
        None => ("From the cache".to_string(), dash(), String::new()),
        Some(c) if c.library > c.play_hits => (
            "From the game\u{2019}s files".to_string(),
            thousands(c.library),
            "its own library".to_string(),
        ),
        Some(c) => (
            "From the cache".to_string(),
            thousands(c.play_hits),
            match c.ready_share {
                Some(s) => format!("{}% of what it asked for", (s * 100.0).round() as u64),
                None if c.play_hits + c.play_compiles > 0 => String::new(),
                None if c.rt_ready + c.rt_compiles > 0 => {
                    "it asked for ray tracing only".to_string()
                }
                None => "none asked for while playing".to_string(),
            },
        ),
    };
    let mut compiled_note = match (c, worst_ms) {
        (Some(c), _) if c.play_compiles == 0 => "none".to_string(),
        (Some(_), Some(ms)) => format!("slowest {} ms", ms.round() as u64),
        _ => String::new(),
    };
    // the number stays the one the Overview gives; the ray tracing ones are told beside it
    if let Some(c) = c.filter(|c| c.rt_compiles > 0) {
        compiled_note = match (c.play_compiles, compiled_note.as_str()) {
            (0, _) => format!("and {} for ray tracing", thousands(c.rt_compiles)),
            (_, "") => format!("+{} ray tracing", thousands(c.rt_compiles)),
            (_, slowest) => format!("{slowest}, +{} ray tracing", thousands(c.rt_compiles)),
        };
    }
    let start_note = format!(
        "{} {} compiled at start",
        thousands(start),
        if start == 1 { "shader" } else { "shaders" }
    );
    let (low, low_note) = if f.no_play {
        (dash(), "loading or compiling the whole time".to_string())
    } else {
        (
            format!("{} fps", f.low1pct_fps.round() as u64),
            format!("average {} fps", f.avg_fps.round() as u64),
        )
    };
    vec![
        source,
        ("Compiled while playing".into(), compiles, compiled_note),
        ("While loading".into(), loading, start_note),
        ("1% low".into(), low, low_note),
    ]
}

/// The name of a setting's row
pub fn setting_label(s: &Setting) -> String {
    match s.key.as_str() {
        "record" => "Record while I play".into(),
        "shared" => "Shared shader hashes".into(),
        "new_shaders" => "When it has new shaders".into(),
        "ray_tracing" => "Ray tracing shaders".into(),
        "compile_limit_gb" => "Compile size limit".into(),
        "add_all_ready" => "Leave out of \u{201c}Add all ready\u{201d}".into(),
        "graphics_api" => "Graphics API".into(),
        "careful" => "Careful compile".into(),
        _ if !s.label.is_empty() => s.label.clone(),
        _ => s.key.clone(),
    }
}

fn upper_first(t: &str) -> String {
    let mut c = t.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

/// The word of one choice of a setting: SCSKiller's own label for it when it has one
fn choice_word(s: &Setting, v: &str) -> String {
    if let Some(i) = s.choices.iter().position(|c| c == v)
        && let Some(l) = s.choice_labels.get(i).filter(|l| !l.trim().is_empty())
    {
        return l.trim().to_string();
    }
    match v {
        "on" | "true" => "On".into(),
        "off" | "false" => "Off".into(),
        "d3d11" | "d3d12" | "d3d10" | "d3d9" => api_name(&v.to_uppercase()),
        o => upper_first(o),
    }
}

/// "On" and "Off" read better small inside brackets; a label ("Notify me") stays as it is
fn in_brackets(w: String) -> String {
    match w.as_str() {
        "On" | "Off" => w.to_lowercase(),
        _ => w,
    }
}

/// What the row shows: "Default (on)", "Follows Settings (Notify me)", "No limit", "Auto (DirectX 12)"
pub fn setting_value(s: &Setting) -> String {
    let v = s.value.as_str();
    let applied = s.effective.as_deref().map(|e| choice_word(s, e));
    match (s.key.as_str(), v) {
        ("add_all_ready", "in") => "Off".into(),
        ("add_all_ready", "out") => "On".into(),
        ("compile_limit_gb", "none") => "No limit".into(),
        ("compile_limit_gb", n) => format!("{n} GB"),
        ("graphics_api", "auto") => match applied {
            Some(a) => format!("Auto ({a})"),
            None => "Auto".into(),
        },
        (_, "follow") | ("new_shaders", "default") => match applied {
            Some(a) => format!("Follows Settings ({})", in_brackets(a)),
            None => "Follows Settings".into(),
        },
        (_, "default") => match applied {
            Some(a) => format!("Default ({})", in_brackets(a)),
            None => "Default".into(),
        },
        _ => choice_word(s, v),
    }
}

/// The value a row takes `step` places on (wrapping round); None when there is nothing to choose
pub fn setting_step(s: &Setting, step: i32) -> Option<String> {
    let n = s.choices.len() as i32;
    if n < 2 {
        return None;
    }
    let at = s.choices.iter().position(|c| *c == s.value).unwrap_or(0) as i32;
    Some(s.choices[(at + step).rem_euclid(n) as usize].clone())
}

/// What a setting does, in a paragraph (starting with why it cannot be changed, when it cannot). None for the keys the page words
/// from the status row (`record`, `shared`) and for a key this console has no text for.
pub fn setting_text(s: &Setting) -> Option<String> {
    let t = match s.key.as_str() {
        "record_alongside_mod" => {
            "Keeps a mod\u{2019}s own d3d12.dll working: SCSKiller records through the mod\u{2019}s file instead of putting its own beside the game. It only matters when a mod\u{2019}s d3d12.dll is in the game folder."
        }
        "new_shaders" => {
            "What SCSKiller does when this game has shaders it has not compiled yet, after an update or a new driver: nothing, tell you, or compile them by itself (and tell you, or say nothing). Follow Settings takes the choice made in SCSKiller\u{2019}s own settings."
        }
        "ray_tracing" => {
            "Compiles the game\u{2019}s ray tracing pipelines too. They take long and a lot of disk, and only matter when you play with ray tracing on. Off leaves them out; Default takes SCSKiller\u{2019}s own choice."
        }
        "compile_limit_gb" => {
            "The most disk this game\u{2019}s shader cache may take, in GB. A compile that would go past it stops early and keeps what it has. No limit lets it grow as big as it needs."
        }
        "add_all_ready" => {
            "Keeps this game out of \u{201c}Add all ready\u{201d} on the games list. Turn it on when you do not want the game compiled along with the rest."
        }
        "graphics_api" => {
            "Which graphics API SCSKiller compiles for. Auto uses what it found in the game; choose one when the game can run on more than one and you play it on the other."
        }
        "careful" => {
            "A slower, gentler compile for graphics cards whose driver can fail on a big one. Turn it on if a compile keeps crashing."
        }
        _ => return None,
    };
    Some(match &s.why_not {
        Some(w) if !s.can_change => {
            let w = w.trim().trim_end_matches('.');
            format!("Cannot be changed: {w}. {t}")
        }
        _ => t.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = include_str!("../../../../research/scskiller-frontend/status-sample.json");
    const REAL: &str = include_str!("../../../../research/scskiller-frontend/status-real.json");
    const QUEUE: &str = include_str!("../../../../research/scskiller-frontend/queue-sample.jsonl");
    /// what SCSKiller 1.4.10 answered to the words before each line, with other games
    const QUEUE_REAL: &str =
        include_str!("../../../../research/scskiller-frontend/queue-real.jsonl");
    /// the same: a game taken out at work and added again at once
    const QUEUE_AGAIN: &str =
        include_str!("../../../../research/scskiller-frontend/queue-real-again.jsonl");

    #[test]
    fn both_samples_read() {
        for t in [SAMPLE, REAL] {
            let s = parse_status(t).unwrap();
            assert_eq!(s.games.len(), 12);
            assert_eq!(s.gpu_name, "NVIDIA GeForce RTX 5070 Ti");
            assert!(s.games.iter().any(|g| g.kind == Kind::Stale));
        }
        assert!(parse_status("not json").is_err());
        assert!(parse_status("{\"a\":1}").is_err());
    }

    #[test]
    fn the_queue_sample_reads() {
        let mut it = QUEUE.lines().filter_map(parse_queue_line);
        match it.next() {
            Some(Line::Queue { running, items }) => {
                assert!(running);
                assert_eq!(items.len(), 3);
                assert!(items[0].working());
                assert!(items[1].waiting());
                assert_eq!(items[0].fraction().map(|f| (f * 100.0) as u32), Some(41));
            }
            o => panic!("{o:?}"),
        }
        assert_eq!(it.next(), Some(Line::Idle));
        // null counts while an item waits
        let l = parse_queue_line(
            r#"{"event":"queue","running":false,"items":[{"game":"a","stage":"Waiting","done":null,"total":null,"failed":null,"per_second":null,"eta_seconds":12.5}]}"#,
        );
        match l {
            Some(Line::Queue { items, .. }) => {
                assert_eq!(items[0].done, None);
                assert_eq!(items[0].fraction(), None);
                assert_eq!(items[0].eta_seconds, Some(12.5));
            }
            o => panic!("{o:?}"),
        }
        assert_eq!(parse_queue_line("garbage"), None);
    }

    #[test]
    fn the_real_queue_tells_a_pause_from_a_stop() {
        // what is listed last after each word
        let mut said: Vec<(&str, Vec<QItem>)> = Vec::new();
        for l in QUEUE_REAL.lines() {
            match (l.strip_prefix("# > "), parse_queue_line(l)) {
                (Some(word), _) => said.push((word, Vec::new())),
                (None, Some(Line::Queue { items, .. })) => said.last_mut().unwrap().1 = items,
                (None, l) => assert_eq!(l, Some(Line::Idle)),
            }
        }
        let after = |word: &str| &said.iter().find(|s| s.0 == word).unwrap().1;
        let paused = after("pause");
        assert!(paused[0].held() && paused[0].working() && paused[1].failed());
        assert!(user_holds(false, paused));
        assert!(!user_holds(true, after("resume")));
        let stopped = after("stop");
        assert!(stopped.iter().all(QItem::finished) && stopped[1].stopped());
        assert!(!user_holds(true, stopped));
        assert!(after("remove steam:1000002").is_empty());
    }

    #[test]
    fn a_game_added_again_while_its_old_run_ends_is_started_again() {
        let id = "steam:1000001";
        let mut asked_for = vec![(id.to_string(), Ask::Told), ("steam:2".into(), Ask::Kept)];
        let none = HashSet::new();
        let mut starts = Vec::new();
        let lines: Vec<&str> = QUEUE_AGAIN.lines().collect();
        for (n, l) in lines.iter().enumerate() {
            if let Some(Line::Queue { mut items, .. }) = parse_queue_line(l) {
                if asked(&mut items, &mut asked_for, &none) {
                    starts.push(n);
                }
                // it never looks as if it were over
                assert!(items.iter().all(|i| !i.finished()), "line {n}");
            }
        }
        // once, right before the "start" that took it up again
        let start = lines.iter().rposition(|l| *l == "# > start").unwrap();
        assert_eq!(starts, [start - 1]);
        // the one the old process was not told of is still to come
        assert_eq!(asked_for, [("steam:2".to_string(), Ask::Kept)]);
    }

    #[test]
    fn a_game_that_was_asked_for_leaves_with_its_end() {
        let item = |stage: &str| QItem {
            game: "a".into(),
            stage: stage.into(),
            ..Default::default()
        };
        let mut a = vec![("a".to_string(), Ask::Told)];
        let (none, out) = (HashSet::new(), HashSet::from(["a".to_string()]));
        // lines from before it was told: it is not there, it ended or was stopped the last time, it is still at work and was
        // taken out
        assert!(!asked(&mut [], &mut a, &none));
        assert!(!asked(&mut [item("Failed")], &mut a, &none));
        assert!(!asked(&mut [item("Stopped")], &mut a, &none));
        assert!(!asked(&mut [item("Warming")], &mut a, &out));
        assert_eq!(a[0].1, Ask::Told);
        assert!(!asked(&mut [item("Warming")], &mut a, &none));
        assert_eq!(a[0].1, Ask::Listed);
        assert!(!asked(&mut [item("Done")], &mut a, &none));
        assert!(a.is_empty());
        // one nobody asked for is left alone
        let mut l = [item("Stopped")];
        assert!(!asked(&mut l, &mut a, &none) && l[0].stopped());
        // a process that is ending says nothing about what the next one gets
        let mut a = vec![("a".to_string(), Ask::Kept)];
        assert!(!asked(&mut [item("Done")], &mut a, &none));
        assert_eq!(a[0].1, Ask::Kept);
    }

    #[test]
    fn a_reason_is_a_sentence() {
        let why = |t: &str| {
            let error = Some(t.to_string());
            QItem {
                error,
                ..Default::default()
            }
            .reason()
        };
        assert_eq!(
            why("not ready: Steam names no Proton for it: start it once from Steam"),
            "Steam names no Proton for it: start it once from Steam."
        );
        assert_eq!(why("the disk is full."), "The disk is full.");
        assert_eq!(why(" "), "");
        assert_eq!(QItem::default().reason(), "");
    }

    #[test]
    fn a_standstill_of_its_own_says_why() {
        let item = |stage: &str, note: &str| QItem {
            stage: stage.into(),
            note: Some(note.into()),
            ..Default::default()
        };
        let own = item(
            "Paused",
            "stopped while Test Game is running: continues when it exits (process 4711: /games/test.exe)",
        );
        assert_eq!(
            own.why().as_deref(),
            Some("Stopped while Test Game is running: continues when it exits.")
        );
        assert!(own.paused() && !own.held());
        // a pause of the user's from before stays one behind it
        assert!(user_holds(true, std::slice::from_ref(&own)));
        assert!(!user_holds(false, &[own]));
        assert_eq!(item("Waiting", "Starting the compile").why(), None);
    }

    #[test]
    fn a_game_taken_out_did_not_end() {
        let queue = |l: &[(&str, &str)]| -> Vec<QItem> {
            l.iter()
                .map(|(game, stage)| QItem {
                    game: game.to_string(),
                    stage: stage.to_string(),
                    ..Default::default()
                })
                .collect()
        };
        let busy = queue(&[("a", "Warming"), ("b", "Waiting")]);
        let next = queue(&[("b", "Indexing")]);
        let mut dropped = HashSet::from(["a".to_string()]);
        // a line that was on its way still lists it
        assert!(ended(&busy, &busy, &mut dropped).is_empty());
        assert!(ended(&busy, &next, &mut dropped).is_empty());
        assert!(dropped.is_empty());
        assert_eq!(ended(&next, &[], &mut dropped), [("b".to_string(), None)]);
        let mut over = queue(&[("a", "Done"), ("b", "Failed"), ("c", "Stopped")]);
        over[1].error = Some("no room".into());
        assert_eq!(
            ended(&next, &over, &mut dropped),
            [
                ("a".to_string(), None),
                ("b".into(), Some("No room.".into()))
            ]
        );
        // each end is told once: they stay listed until the next start, and go without a word
        assert!(ended(&over, &over, &mut dropped).is_empty());
        assert!(ended(&over, &[], &mut dropped).is_empty());
        // the second try that fails at once is an end of its own
        let more = queue(&[("a", "Done"), ("b", "Waiting")]);
        assert!(ended(&over, &more, &mut dropped).is_empty());
        assert_eq!(ended(&more, &over, &mut dropped).len(), 1);
    }

    #[test]
    fn words() {
        assert_eq!(thousands(405884), "405,884");
        assert_eq!(thousands(7), "7");
        assert_eq!(thousands(1000), "1,000");
        assert_eq!(span_text(0.87), "under a minute");
        assert_eq!(took_text(7190.0), "2 h");
        assert_eq!(took_text(3570.0), "1 h");
        assert_eq!(took_text(3400.0), "57 min");
        assert_eq!(span_text(3570.0), "about 1 h");
        assert_eq!(span_text(4500.0), "about 1 h 15 min");
        assert_eq!(speed_text(0.4), "under 1 a second");
        assert_eq!(speed_text(2.46), "2.5 a second");
        assert_eq!(speed_text(1240.2), "1,240 a second");
        assert_eq!(span_text(3.6), "about 3 s");
        assert_eq!(span_text(1748.4), "about 29 min");
        assert_eq!(span_text(172.1), "about 3 min");
        assert_eq!(span_text(5400.0), "about 1 h 30 min");
        assert_eq!(bytes_text(222_265_244), "212 MB");
        assert_eq!(date_text("2026-12-18T01:41:06+00:00", 2026), "Dec 18");
        assert_eq!(date_text("2025-11-03T01:41:06+00:00", 2026), "Nov 3, 2025");
        assert_eq!(gpu_short("NVIDIA GeForce RTX 5070 Ti"), "RTX 5070 Ti");
        assert_eq!(year_of(1_797_000_000), 2026);
        assert_eq!(year_of(0), 1970);
        assert_eq!(store_label("gog"), "GOG");
        assert_eq!(left_text(120.0), "about 2 min left");
        assert_eq!(api_name("D3D11 or D3D12"), "DirectX 11 or 12");
        assert_eq!(api_name("Vulkan"), "Vulkan");
        assert_eq!(
            engine_name("REDengine 4 DXIL").as_deref(),
            Some("REDengine 4")
        );
        assert_eq!(
            engine_name("RE Engine PAK 4.1").as_deref(),
            Some("RE Engine")
        );
        assert_eq!(engine_name("Carved DXBC"), None);
        assert_eq!(engine_name("Carved"), None);
        assert_eq!(
            engine_name("REDengine 3 DX12").as_deref(),
            Some("REDengine 3")
        );
        assert_eq!(engine_name("Unreal 5.1").as_deref(), Some("Unreal 5.1"));
        assert_eq!(
            engine_name("Naughty Dog ndshader").as_deref(),
            Some("Naughty Dog engine")
        );
    }

    #[test]
    fn the_1_28_fields_read() {
        let s = parse_status(REAL).unwrap();
        let w3 = s.games.iter().find(|g| g.id == "steam:292030").unwrap();
        assert_eq!(w3.recording_bytes, Some(642_500));
        assert_eq!(w3.warm_failed, Some(0));
        assert!(!w3.recording_paused);
        assert_eq!(w3.no_stutter, None);
        assert_eq!(w3.launch_line, None);
        assert_eq!(w3.last_play.as_ref().unwrap().startup_compiles, 0);
        let cp = s.games.iter().find(|g| g.id == "steam:1091500").unwrap();
        assert_eq!(cp.last_play.as_ref().unwrap().startup_compiles, 14);
        let mh = s.games.iter().find(|g| g.id == "steam:2246340").unwrap();
        assert_eq!(mh.warm_failed, Some(16));
    }

    #[test]
    fn the_driver_reason() {
        let s = parse_status(REAL).unwrap();
        let doom = s.games.iter().find(|g| g.name == "DOOM Eternal").unwrap();
        assert!(driver_changed(doom));
        assert_eq!(driver_after(doom).as_deref(), Some("620.85.02"));
        let re = s
            .games
            .iter()
            .find(|g| g.name.starts_with("Resident"))
            .unwrap();
        assert!(!driver_changed(re));
    }

    #[test]
    fn compiled_line_is_honest() {
        use Kind::*;
        assert_eq!(compiled_line(&[Warmed, Warmed]), "Everything is compiled");
        assert_eq!(
            compiled_line(&[Warmed, NeedsRecording]),
            "All compiled \u{b7} 1 needs a recording"
        );
        assert_eq!(
            compiled_line(&[Warmed, Unsupported]),
            "Everything is compiled"
        );
        assert_eq!(compiled_line(&[Warmed, Stale]), "1 game can compile");
        assert_eq!(compiled_line(&[Unsupported]), "Nothing to compile");
    }
    #[test]
    fn day_changes_at_local_midnight() {
        assert_eq!(day_number(86_399, 0), 0);
        assert_eq!(day_number(86_400, 0), 1);
        assert_eq!(day_number(86_399, 3 * 3600), 1);
        assert_eq!(day_number(0, -3600), -1);
    }
    #[test]
    fn sections_keep_their_order() {
        assert!(section(Kind::Stale).0 < section(Kind::Warmed).0);
        assert!(section(Kind::Warmed).0 < section(Kind::NeedsRecording).0);
        assert!(section(Kind::NeedsRecording).0 < section(Kind::Unsupported).0);
        assert_eq!(compile_text(Kind::Unsupported), "");
    }

    const WITCHER: &str = include_str!("../../../../tests/nxe-net/fake/game-steam:292030.json");
    const CYBERPUNK: &str = include_str!("../../../../tests/nxe-net/fake/game-steam:1091500.json");

    #[test]
    fn the_saved_games_read() {
        let w = parse_game(WITCHER).unwrap();
        assert_eq!(w.sources.len(), 7);
        assert_eq!(w.sources[0].count, 64832);
        assert_eq!(w.settings.len(), 8);
        assert_eq!(w.sessions.len(), 3);
        assert!(w.sessions[0].current);
        let st = w.stutter.as_ref().unwrap();
        assert_eq!(st.severity, "moderate");
        assert!(!st.source_is_url);
        let f = w.frames.as_ref().unwrap();
        assert_eq!(f.peaks.len(), 1200);
        assert_eq!(f.hitches.len(), 8);
        assert_eq!(f.hitches[0].cause, "loading");
        assert!(!f.hitches[0].in_play);
        assert_eq!(f.creates.as_ref().unwrap().play_compiles, 17);
        let c = parse_game(CYBERPUNK).unwrap();
        assert!(c.stutter.is_none());
        assert_eq!(c.sessions.len(), 6);
        assert!(
            c.frames
                .as_ref()
                .unwrap()
                .creates
                .as_ref()
                .unwrap()
                .ready_share
                .is_none()
        );
        assert!(parse_game("nope").is_err());
        assert!(parse_game("{\"schema\":1}").is_err());
        assert!(
            parse_game("{\"game\":{\"frames\":null,\"stutter\":null}}")
                .unwrap()
                .frames
                .is_none()
        );
    }

    #[test]
    fn a_set_answer_reads() {
        let ok = r#"{"event":"set","key":"record","value":"on","settings":[{"key":"record","label":"Record","value":"on","effective":true,"choices":["default","on","off"],"can_change":true}]}"#;
        let s = parse_set(ok).unwrap();
        assert_eq!(s[0].value, "on");
        let no = r#"{"event":"error","message":"Not for this game."}"#;
        assert_eq!(parse_set(no).unwrap_err(), "Not for this game.");
        assert!(parse_set("").is_err());
        assert!(parse_set("{\"event\":\"x\"}").is_err());
    }

    #[test]
    fn times_read_in_local_time() {
        // 22:49:44 UTC on 2026-12-17: three hours ahead it is already the next day
        let t = 1_797_547_784;
        assert_eq!(clock_text(t, 3 * 3600, 2026), "Dec 18, 1:49 AM");
        assert_eq!(clock_text(t, 0, 2026), "Dec 17, 10:49 PM");
        assert_eq!(clock_text(t, 3 * 3600, 2027), "Dec 18, 2026, 1:49 AM");
        assert_eq!(
            clock_text(1_797_552_000 - 1_797_552_000 % 86_400 + 12 * 3600, 0, 2026),
            "Dec 18, 12:00 PM"
        );
        assert_eq!(
            clock_text(1_797_552_000 - 1_797_552_000 % 86_400, 0, 2026),
            "Dec 18, 12:00 AM"
        );
        assert_eq!(year_of(t), 2026);
    }

    #[test]
    fn the_sessions_and_sources_read_well() {
        let w = parse_game(WITCHER).unwrap();
        assert_eq!(
            session_line(&w.sessions[0], 3 * 3600, 2026),
            "Dec 18, 1:49 AM \u{b7} 4 min \u{b7} no stutter"
        );
        assert_eq!(stutter_count(1), "1 stutter");
        assert_eq!(stutter_count(5), "5 stutters");
        let rows: Vec<_> = w.sources.iter().map(source_row).collect();
        assert_eq!(
            rows[0],
            (
                "In the plan".into(),
                "64,832 pipelines".into(),
                String::new()
            )
        );
        assert_eq!(rows[1].0, "Your play recordings");
        assert_eq!(
            rows[5],
            (
                "Ray tracing libraries".into(),
                "4,636".into(),
                "4,532 not compiled".into()
            )
        );
        assert_eq!(rows[6], ("Left out".into(), "12,472".into(), String::new()));
        let n = stutter_note(w.stutter.as_ref().unwrap(), 2026);
        assert!(
            n.starts_with("SCSKiller says: Its DirectX 12 build compiles shaders"),
            "{n}"
        );
        assert!(n.ends_with("(SCSKiller measurement, Oct 3)"), "{n}");
        let url = Stutter {
            reason: "Bad.".into(),
            source: Some("https://www.example.com/a?b".into()),
            source_is_url: true,
            date: Some("2025-01-02".into()),
            ..Stutter::default()
        };
        assert_eq!(
            stutter_note(&url, 2026),
            "SCSKiller says: Bad. (example.com, Jan 2, 2025)"
        );
    }

    #[test]
    fn a_session_turns_without_a_read() {
        let text = include_str!("../../../../tests/nxe-net/fake/game-steam:292030.json");
        let mut j: J = serde_json::from_str(text).unwrap();
        // an older SCSKiller: no frame times in the rows, so the play has to be asked for and nothing stands meanwhile
        let mut d = parse_game(text).unwrap();
        assert!(d.sessions.iter().all(|x| x.frames.is_none()));
        let second = d.sessions[1].launch_unix_ms;
        assert_eq!(d.turn_to(1), Some(second));
        assert!(d.frames.is_none() && d.frames_note.is_none());
        // this one: the rows bring them, and one was not kept
        let f = j["game"]["frames"].clone();
        for s in j["game"]["sessions"].as_array_mut().unwrap() {
            s["frames"] = f.clone();
            s["frames"]["launch_unix_ms"] = s["launch_unix_ms"].clone();
        }
        j["game"]["sessions"][2]["has_frames"] = J::Bool(false);
        j["game"]["sessions"][2]["frames"] = J::Null;
        let mut d = parse_game(&j.to_string()).unwrap();
        assert_eq!(d.turn_to(1), None);
        assert_eq!(d.frames.as_ref().unwrap().launch_unix_ms, second);
        assert_eq!(d.turn_to(2), None);
        assert!(d.frames.is_none());
        assert_eq!(d.frames_note.as_deref(), Some(NO_RECORD));
        assert_eq!(d.turn_to(0), None);
        assert!(d.frames.is_some() && d.frames_note.is_none());
        assert_eq!(d.turn_to(9), None);
        // only the last play is the last play
        assert!(d.earlier(0).is_none());
        assert_eq!(d.earlier(1).unwrap().launch_unix_ms, second);
        assert!(d.earlier(9).is_none());
        // no row is marked: the newest counts as the last play
        for x in &mut d.sessions {
            x.current = false;
        }
        assert!(d.earlier(0).is_none());
        assert!(d.earlier(1).is_some());
    }

    #[test]
    fn the_chart_is_scaled_to_the_play() {
        let w = parse_game(WITCHER).unwrap();
        let f = w.frames.as_ref().unwrap();
        let ymax = chart_ymax(f);
        assert!((100.0..=400.0).contains(&ymax));
        assert_eq!(ymax % 50.0, 0.0);
        let c = chart(f).unwrap();
        assert!(c.line.starts_with("M 0.0 "));
        assert!(c.line.contains(" L 1000.0 "));
        assert!(c.area.ends_with("L 1000.0 240.0 L 0.0 240.0 Z"));
        // the highest peak of the start-up is cut at the top: its y is 0
        let top = Frames {
            duration_ms: 1000.0,
            peaks: vec![10.0, 500.0, 10.0],
            ..Frames::default()
        };
        assert_eq!(chart_ymax(&top), 400.0);
        let c = chart(&top).unwrap();
        assert!(c.line.contains("L 500.0 0.0"), "{}", c.line);
        assert!(c.line.starts_with("M 0.0 "));
        assert_eq!(c.x_ticks[1], (1.0, "1 s".to_string()));
        assert_eq!(c.y_ticks[0], (50.0 / 400.0, "50 ms".to_string()));
        assert_eq!(c.y_ticks.last().unwrap(), &(1.0, "400 ms".to_string()));
        // the usual case: the scale is 100 and the ticks are 50 and 100
        let calm = Frames {
            duration_ms: 1000.0,
            peaks: vec![5.0, 6.0, 7.0],
            ..Frames::default()
        };
        let c = chart(&calm).unwrap();
        assert_eq!(
            c.y_ticks,
            vec![(0.5, "50 ms".to_string()), (1.0, "100 ms".to_string())]
        );
        // a start-up band, the loading hitch as a band, a play hitch as a dot at the line
        assert_eq!(c.marks.len(), 0);
        let m = chart(f).unwrap().marks;
        assert!(m[0].2 == "loading" && m[0].0 == 0.0 && m[0].3 > 0.0);
        assert!(m.iter().any(|k| k.2 == "hitch" && k.1 > 0.0 && k.1 <= 1.0));
        assert!(chart(&Frames::default()).is_none());
    }

    #[test]
    fn the_cards_say_what_happened() {
        let w = parse_game(WITCHER).unwrap();
        let cards = last_cards(w.frames.as_ref().unwrap(), Some(48.0));
        assert_eq!(
            cards[0],
            (
                "From the cache".into(),
                "442".into(),
                "96% of what it asked for".into()
            )
        );
        assert_eq!(
            cards[1],
            (
                "Compiled while playing".into(),
                "17".into(),
                "slowest 48 ms, +16 ray tracing".into()
            )
        );
        assert!(cards[2].1.ends_with("slow frames") || cards[2].1 == "1 slow frame");
        assert_eq!(cards[2].2, "0 shaders compiled at start");
        assert_eq!(cards[3].1, "22 fps");
        let c = parse_game(CYBERPUNK).unwrap();
        let cards = last_cards(c.frames.as_ref().unwrap(), None);
        assert_eq!(cards[0].1, "0");
        assert_eq!(cards[0].2, "it asked for ray tracing only");
        assert_eq!(cards[1].1, "0");
        assert_eq!(cards[1].2, "and 6 for ray tracing");
        assert_eq!(cards[2].2, "8 shaders compiled at start");
        // a game with its own library (Monster Hunter Wilds): that is the number to show, not the cache's 0
        let own = Frames {
            creates: Some(Creates {
                library: 25_576,
                ..Creates::default()
            }),
            ..Frames::default()
        };
        assert_eq!(
            last_cards(&own, None)[0],
            (
                "From the game\u{2019}s files".into(),
                "25,576".into(),
                "its own library".into()
            )
        );
        let none = Frames {
            no_play: true,
            ..Frames::default()
        };
        assert_eq!(last_cards(&none, None)[0].1, "\u{2014}");
        let quiet = Frames {
            creates: Some(Creates::default()),
            ..Frames::default()
        };
        let cards = last_cards(&quiet, Some(0.0));
        assert_eq!(cards[0].2, "none asked for while playing");
        assert_eq!(cards[1].2, "none");
        assert_eq!(
            last_cards(&none, None)[3],
            (
                "1% low".into(),
                "\u{2014}".into(),
                "loading or compiling the whole time".into()
            )
        );
    }

    #[test]
    fn settings_have_words() {
        let w = parse_game(WITCHER).unwrap();
        let v: Vec<_> = w
            .settings
            .iter()
            .map(|s| (setting_label(s), setting_value(s)))
            .collect();
        assert_eq!(v[0], ("Record while I play".into(), "Default (on)".into()));
        assert_eq!(v[1].1, "Follows Settings (on)");
        assert_eq!(v[2].1, "Off");
        assert_eq!(
            v[3],
            (
                "When it has new shaders".into(),
                "Follows Settings (Notify me)".into()
            )
        );
        assert_eq!(v[4].1, "Default (on)");
        assert_eq!(v[5].1, "No limit");
        assert_eq!(
            v[6],
            (
                "Leave out of \u{201c}Add all ready\u{201d}".into(),
                "Off".into()
            )
        );
        assert_eq!(v[7], ("Graphics API".into(), "Auto (DirectX 12)".into()));
        let mut s = w.settings[5].clone();
        s.value = "16".into();
        assert_eq!(setting_value(&s), "16 GB");
        assert_eq!(setting_step(&s, 1).as_deref(), Some("32"));
        assert_eq!(setting_step(&w.settings[5], -1).as_deref(), Some("128"));
        let mut a = w.settings[6].clone();
        assert_eq!(setting_step(&a, 1).as_deref(), Some("out"));
        a.value = "out".into();
        assert_eq!(setting_value(&a), "On");
        assert!(setting_step(&Setting::default(), 1).is_none());
        assert!(
            setting_text(&w.settings[2])
                .unwrap()
                .starts_with("Cannot be changed: no mod")
        );
        assert!(
            setting_text(&w.settings[3])
                .unwrap()
                .starts_with("What SCSKiller does")
        );
        assert!(setting_text(&w.settings[0]).is_none());
    }
}
