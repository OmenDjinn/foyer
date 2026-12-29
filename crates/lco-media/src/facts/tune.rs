//! The music of a game: the user's own file, a soundtrack that lies on this computer, or, when the user allows it, a piece
//! of its main theme from YouTube by yt-dlp; while there is none, the sound of its trailer.
//! SPDX-License-Identifier: GPL-3.0-only
use super::{disk, files, net::Net, trailer, tube};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};

/// so much of a found piece is kept (seconds)
const LONG: u32 = 120;
const SONGS: [&str; 4] = ["ogg", "mp3", "flac", "wav"];
/// names of the folders soundtracks come in
const FOLDERS: [&str; 5] = [
    "soundtrack",
    "ost",
    "bonus/soundtrack",
    "extras/soundtrack",
    "extras/ost",
];

fn song(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| SONGS.iter().any(|s| s.eq_ignore_ascii_case(e)))
}

/// A folder in which there are songs: itself, or the first one in it.
fn songs(d: &Path, deep: bool) -> Option<PathBuf> {
    let mut l: Vec<PathBuf> = std::fs::read_dir(d)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .collect();
    if l.iter().any(|p| song(p) && p.is_file()) {
        return Some(d.into());
    }
    l.sort();
    l.iter()
        .filter(|p| deep && p.is_dir())
        .find_map(|p| songs(p, false))
}

/// The user's own: `<slug>.ogg` and the like, or a folder `<slug>` of songs.
pub fn own(dir: &Path, slug: &str) -> Option<PathBuf> {
    if slug.is_empty() || slug.contains('/') || slug.starts_with('.') {
        return None;
    }
    let f = SONGS.iter().map(|e| dir.join(format!("{slug}.{e}")));
    f.into_iter()
        .find(|p| p.is_file())
        .or_else(|| songs(&dir.join(slug), false))
}

/// A name without what makes it look different in two places.
fn plain(t: &str) -> String {
    t.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Is this folder of Steam's music the soundtrack of that game, and not of its successor?
fn of_game(folder: &str, game: &str) -> bool {
    let (f, g) = (plain(folder), plain(game));
    let rest = f.strip_prefix(&g).unwrap_or("no");
    g.len() >= 3
        && [
            "",
            "soundtrack",
            "ost",
            "theoriginalsoundtrack",
            "originalsoundtrack",
            "officialsoundtrack",
        ]
        .iter()
        .chain(&[
            "originalgamesoundtrack",
            "gamesoundtrack",
            "originalscore",
            "thesoundtrack",
        ])
        .any(|e| rest == *e)
}

/// The soundtrack that came with the game, or that Steam has beside it.
fn beside(game: &super::GameRef, place: &disk::Place, roots: &disk::Roots) -> Option<PathBuf> {
    if !place.dir.is_empty() {
        let d = Path::new(&place.dir);
        let l: Vec<PathBuf> = std::fs::read_dir(d)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .collect();
        let named = |n: &str| {
            l.iter()
                .find(|p| p.file_name().is_some_and(|f| f.eq_ignore_ascii_case(n)))
                .cloned()
        };
        for f in FOLDERS {
            let found = match f.split_once('/') {
                Some((a, b)) => named(a).and_then(|p| {
                    let m = std::fs::read_dir(p).ok()?.flatten().map(|e| e.path());
                    m.into_iter()
                        .find(|p| p.file_name().is_some_and(|f| f.eq_ignore_ascii_case(b)))
                }),
                None => named(f),
            };
            if let Some(s) = found.and_then(|p| songs(&p, true)) {
                return Some(s);
            }
        }
    }
    let steam = [
        ".local/share/Steam",
        ".steam/steam",
        ".var/app/com.valvesoftware.Steam/.local/share/Steam",
    ];
    let mut libs: Vec<PathBuf> = steam
        .iter()
        .map(|d| roots.home.join(d).join("steamapps"))
        .collect();
    for l in libs.clone() {
        let t = std::fs::read_to_string(l.join("libraryfolders.vdf")).unwrap_or_default();
        libs.extend(t.lines().filter_map(|l| {
            let l: Vec<&str> = l.trim().split('"').collect();
            (l.get(1) == Some(&"path"))
                .then(|| Path::new(l.get(3).unwrap_or(&"")).join("steamapps"))
        }));
    }
    libs.iter().find_map(|l| {
        let d = std::fs::read_dir(l.join("music")).ok()?.flatten();
        let mut d = d.filter(|e| of_game(&e.file_name().to_string_lossy(), &game.name));
        d.find_map(|e| songs(&e.path(), true))
    })
}

/// What a piece that was found is kept under.
fn kept_as(game: &super::GameRef) -> String {
    format!("tune:1:{}", plain(&game.name))
}

/// What the sound of its trailer is kept under: never taken for its theme.
fn stands_as(game: &super::GameRef) -> String {
    format!("tune:trailer:1:{}", plain(&game.name))
}

/// the found pieces have a folder of their own: the pictures and trailers do not push them out
const SHELF: &str = "tunes";
/// all of them together
const SHELF_ALL: u64 = 1500 << 20;
/// a game whose theme was not found is not looked for again by the whole library so soon (seconds)
const MISSED_FOR: u64 = 7 * 24 * 3600;

fn shelf(media: &Path) -> PathBuf {
    media.join(SHELF)
}

/// The piece that was found before, also where the older ones lay.
fn kept(media: &Path, game: &super::GameRef) -> Option<PathBuf> {
    let name = kept_as(game);
    let p = files::have(&shelf(media), &name).or_else(|| files::have(media, &name))?;
    files::used(&p);
    Some(p)
}

/// The music of a game that is on this computer already: nobody is asked.
pub fn here(
    media: &Path,
    game: &super::GameRef,
    place: &disk::Place,
    roots: &disk::Roots,
) -> Option<PathBuf> {
    beside(game, place, roots).or_else(|| kept(media, game))
}

/// The sound of its trailer, when it was taken before.
pub fn stood(media: &Path, game: &super::GameRef) -> Option<PathBuf> {
    let p = files::have(&shelf(media), &stands_as(game))?;
    files::used(&p);
    Some(p)
}

fn missed_file(media: &Path) -> PathBuf {
    shelf(media).join("missed")
}

fn now() -> u64 {
    crate::data::now().max(0) as u64
}

/// Was it looked for lately, and not found?
pub fn missed(media: &Path, game: &super::GameRef) -> bool {
    let t = std::fs::read_to_string(missed_file(media)).unwrap_or_default();
    let name = plain(&game.name);
    let now = now();
    t.lines().any(|l| {
        let (n, at) = l.split_once('\t').unwrap_or((l, "0"));
        n == name && now.saturating_sub(at.parse().unwrap_or(0)) < MISSED_FOR
    })
}

/// It was looked for and not found.
pub fn miss(media: &Path, game: &super::GameRef) {
    let f = missed_file(media);
    let t = std::fs::read_to_string(&f).unwrap_or_default();
    let name = plain(&game.name);
    let now = now();
    let mut l: Vec<String> = t
        .lines()
        .filter(|l| {
            let (n, at) = l.split_once('\t').unwrap_or((l, "0"));
            n != name && now.saturating_sub(at.parse().unwrap_or(0)) < MISSED_FOR
        })
        .map(String::from)
        .collect();
    l.push(format!("{name}\t{now}"));
    let _ = std::fs::create_dir_all(shelf(media));
    let _ = std::fs::write(f, l.join("\n") + "\n");
}

/// The search could not be made now: there is no network. That YouTube refuses is another matter (`tube`).
pub fn not_now(error: &str) -> bool {
    let e = error.to_lowercase();
    [
        "unable to download",
        "resolve",
        "timed out",
        "connection",
        "unreachable",
    ]
    .iter()
    .any(|w| e.contains(w))
}

/// The oldest pieces go when there are too many.
pub fn prune(media: &Path) {
    files::prune_to(&shelf(media), SHELF_ALL);
}

/// What is asked for: never more than the name of the game and the year it came out, which tells a game from an older one of
/// the same name.
fn wish(title: &str, year: Option<i32>) -> Option<String> {
    let t: String = title
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || " '-&.!".contains(c) {
                c
            } else {
                ' '
            }
        })
        .collect();
    let mut t: Vec<&str> = t.split_whitespace().collect();
    if t.is_empty() {
        return None;
    }
    let year = year.map(|y| y.to_string()).unwrap_or_default();
    // some have it in their name
    if !year.is_empty() && !t.contains(&year.as_str()) {
        t.push(&year);
    }
    Some(format!(
        "ytsearch5:{} game main theme soundtrack",
        t.join(" ")
    ))
}

/// The music of a game. `net`: it may be looked for outside; `tools`: by other programs; `bench`: the folder it is made in;
/// `year`: when the game came out, only asked for when it is looked for outside.
#[allow(clippy::too_many_arguments)]
pub fn get(
    media: &Path,
    bench: &str,
    net: Option<&Net>,
    tools: bool,
    game: &super::GameRef,
    year: impl FnOnce() -> Option<i32>,
    place: &disk::Place,
    roots: &disk::Roots,
    stop: &AtomicBool,
) -> Result<PathBuf, String> {
    if let Some(p) = here(media, game, place, roots) {
        return Ok(p);
    }
    let name = kept_as(game);
    net.filter(|_| tools).ok_or("not here")?;
    if tube::left(media) > 0 {
        return Err(tube::RESTS.into());
    }
    let want = wish(&game.name, year()).ok_or("no name")?;
    let d = trailer::bench(media, bench)?;
    let mut c = trailer::tube_command()?;
    c.args([
        "--ignore-config",
        "--no-warnings",
        "--no-mtime",
        "--no-part",
        "--quiet",
    ])
    .args(["--socket-timeout", "15", "--retries", "2"])
    // a single piece, not an hour of it and not a jingle; the first that fits
    .args(["--match-filters", "!is_live & duration>45 & duration<1200"])
    .args(["--max-downloads", "1", "--no-playlist"])
    .args(["-f", "ba[abr<=160]/ba/b[height<=360]"])
    .arg("--download-sections")
    .arg(format!("*0-{}", LONG + 10))
    .arg("-o")
    .arg(d.join("raw.%(ext)s"))
    .args(["--", &want]);
    // it ends with an error of its own when it has the one it was asked for
    let said = trailer::run(&mut c, stop);
    let raw = std::fs::read_dir(&d)
        .map_err(|e| e.to_string())?
        .flatten()
        .map(|e| e.path())
        .find(|p| p.file_stem().is_some_and(|s| s == "raw"));
    let Some(raw) = raw else {
        let e = said.err().unwrap_or("nothing came".into());
        if tube::refusal(&e) {
            tube::refused(media);
        }
        return Err(e);
    };
    tube::gave(media);
    let mut c = Command::new("ffmpeg");
    c.args(["-nostdin", "-v", "error", "-y"])
        .args(["-protocol_whitelist", "file"])
        .arg("-i")
        .arg(&raw);
    let made = keep(c, &d, media, &name, stop);
    let _ = std::fs::remove_file(&raw);
    let p = made?;
    // nothing has to stand in for it any more
    if let Some(old) = files::have(&shelf(media), &stands_as(game)) {
        let _ = std::fs::remove_file(old);
    }
    Ok(p)
}

/// The sound of the first of these trailers that is a stream of a store, in place of a theme.
pub fn stand(
    media: &Path,
    bench: &str,
    net: &Net,
    game: &super::GameRef,
    films: &[String],
    stop: &AtomicBool,
) -> Result<PathBuf, String> {
    let mut e = "no trailer of a store".to_string();
    for u in films.iter().filter(|u| trailer::streamed(u)).take(2) {
        if stop.load(SeqCst) {
            return Err("stopped".into());
        }
        let d = trailer::bench(media, bench)?;
        let made = trailer::sound_of(net, u, stop).and_then(|from| {
            let mut c = trailer::stream_command();
            c.args(["-i", &from]);
            keep(c, &d, media, &stands_as(game), stop)
        });
        match made {
            Ok(p) => return Ok(p),
            Err(x) => e = x,
        }
    }
    Err(e)
}

/// Makes a piece of what `c` reads and keeps it as `name`.
fn keep(
    mut c: Command,
    d: &Path,
    media: &Path,
    name: &str,
    stop: &AtomicBool,
) -> Result<PathBuf, String> {
    let to = d.join("a.ogg");
    // no silence around it, as loud as the ambient music, and no hard ends, however long it is
    let quiet = "silenceremove=start_periods=1:start_threshold=-50dB";
    c.args(["-t", &LONG.to_string(), "-map", "0:a:0"])
        .args(["-vn", "-sn", "-dn", "-map_metadata", "-1"])
        .args([
            "-af",
            &format!(
                "{quiet},loudnorm=I=-18:TP=-2,afade=t=in:d=0.4,areverse,{quiet},afade=t=in:d=6,areverse"
            ),
        ])
        .args(["-ar", "44100", "-ac", "2", "-c:a", "libvorbis"])
        .args(["-q:a", "3", "-threads", "2"])
        .arg(&to);
    trailer::run(&mut c, stop)?;
    if stop.load(SeqCst) {
        return Err("stopped".into());
    }
    if std::fs::metadata(&to).map_or(0, |m| m.len()) < 50 << 10 {
        return Err("nothing came".into());
    }
    std::fs::create_dir_all(shelf(media)).map_err(|e| e.to_string())?;
    files::take(&shelf(media), name, &to)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_soundtrack_of_this_game() {
        assert!(of_game("Celeste Soundtrack", "Celeste"));
        assert!(of_game(
            "DOOM Eternal - Original Game Soundtrack",
            "DOOM Eternal™"
        ));
        assert!(!of_game("Hades II Soundtrack", "Hades"));
        assert!(!of_game("Soundtrack", ""));
    }
    #[test]
    fn the_users_own_comes_as_a_file_or_a_folder() {
        let d = std::env::temp_dir().join(format!("lco-tune-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a.ogg"), "x").unwrap();
        std::fs::create_dir(d.join("b")).unwrap();
        assert_eq!(own(&d, "a"), Some(d.join("a.ogg")));
        assert_eq!(own(&d, "b"), None);
        std::fs::write(d.join("b/1.MP3"), "x").unwrap();
        assert_eq!(own(&d, "b"), Some(d.join("b")));
        for bad in ["", "../a", ".."] {
            assert_eq!(own(&d, bad), None);
        }
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn no_network_is_not_a_missing_theme() {
        assert!(not_now(
            "ERROR: query \"x\" page 1: Unable to download API page: Failed to resolve 'www.youtube.com'"
        ));
        // that is YouTube's, and has a pause of its own
        assert!(!not_now(
            "ERROR: [youtube] x: Sign in to confirm you're not a bot"
        ));
        assert!(!not_now("nothing came"));
    }
    #[test]
    fn a_miss_is_remembered_for_a_while() {
        let d = std::env::temp_dir().join(format!("lco-tune-miss-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let g = |n: &str| crate::facts::game("1", n, "", "", "", "");
        assert!(!missed(&d, &g("Celeste")));
        miss(&d, &g("Celeste"));
        miss(&d, &g("Hades"));
        miss(&d, &g("Celeste"));
        assert!(missed(&d, &g("Celeste")) && missed(&d, &g("HADES")));
        assert!(!missed(&d, &g("Hades II")));
        // an old miss is tried again
        std::fs::write(missed_file(&d), "celeste\t5\n").unwrap();
        assert!(!missed(&d, &g("Celeste")));
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn a_kept_piece_is_found_on_its_shelf_and_where_it_lay_before() {
        let d = std::env::temp_dir().join(format!("lco-tune-kept-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(shelf(&d)).unwrap();
        let (a, b) = (
            crate::facts::game("1", "A b", "", "", "", ""),
            crate::facts::game("2", "Cd", "", "", "", ""),
        );
        let n = |g| files::have(&d, &kept_as(g));
        assert!(kept(&d, &a).is_none() && n(&a).is_none());
        let made = d.join("x.ogg");
        std::fs::write(&made, "x").unwrap();
        let p = files::take(&shelf(&d), &kept_as(&a), &made).unwrap();
        assert_eq!(kept(&d, &a), Some(p));
        std::fs::write(&made, "x").unwrap();
        let p = files::take(&d, &kept_as(&b), &made).unwrap();
        assert_eq!(kept(&d, &b), Some(p));
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn the_sound_of_a_trailer_is_never_taken_for_the_theme() {
        let d = std::env::temp_dir().join(format!("lco-tune-stands-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(shelf(&d)).unwrap();
        let g = crate::facts::game("1", "A b", "", "", "", "");
        let made = d.join("x.ogg");
        std::fs::write(&made, "x").unwrap();
        let p = files::take(&shelf(&d), &stands_as(&g), &made).unwrap();
        assert_eq!(stood(&d, &g), Some(p));
        assert_eq!(kept(&d, &g), None);
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn only_the_name_and_the_year_are_asked_for() {
        assert_eq!(
            wish("Brütal Legend: \"X\" $(y)", None).unwrap(),
            "ytsearch5:Brütal Legend X y game main theme soundtrack"
        );
        assert_eq!(
            wish("--", None),
            Some("ytsearch5:-- game main theme soundtrack".into())
        );
        assert_eq!(wish("::", None), None);
        assert_eq!(wish("::", Some(2012)), None);
        assert_eq!(
            wish("Twisted Metal", Some(2012)).unwrap(),
            "ytsearch5:Twisted Metal 2012 game main theme soundtrack"
        );
        // it is in the name already
        assert_eq!(
            wish("F1 2012", Some(2012)).unwrap(),
            "ytsearch5:F1 2012 game main theme soundtrack"
        );
    }
}
