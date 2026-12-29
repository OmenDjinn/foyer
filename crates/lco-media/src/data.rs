//! The user's Lutris library, read only here, as the theme's rows. SPDX-License-Identifier: GPL-3.0-only
use crate::heroes::{Cover, cover_file, decode, square_file};
use lco_core::guide_pictures::{Shape, cut};
use lco_core::library::{Game, Library};
use lco_core::media::Media;
use lco_core::paths::LutrisPaths;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// a picture as bytes: it can be made on any thread
pub struct Pixels {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
}

pub struct Row {
    pub id: i64,
    pub key: String,
    pub name: String,
    pub sort_name: String,
    pub slug: String,
    pub runner: String,
    pub runner_label: String,
    pub platform: String,
    pub source: String,
    pub source_label: String,
    /// its number in the service it comes from
    pub service: String,
    pub appid: String,
    /// when it came out, when Lutris knows
    pub year: Option<i32>,
    pub dir: String,
    /// the name of Lutris' own file of it
    pub config: String,
    pub favourite: bool,
    pub hidden: bool,
    pub categories: Vec<String>,
    pub last: Option<i64>,
    pub seconds: i64,
    /// installed lately and never played
    pub new: bool,
    /// `None`: its pictures were handed over before
    pub art: Option<Art>,
    /// Lutris' cover, while the large one that is shown in its place is not there
    pub no_large: Option<Cover>,
    /// its square cover is not there
    pub no_square: bool,
    /// Lutris' banner: its wide cover is asked for with it
    pub banner: Cover,
}

pub struct Art {
    pub cover: Option<Pixels>,
    pub tile: Pixels,
    pub generated: bool,
}

pub fn label_of(id: &str) -> String {
    match id {
        "wine" => "Wine".into(),
        "linux" => "Linux".into(),
        "steam" => "Steam".into(),
        "gog" => "GOG".into(),
        "egs" => "Epic Games".into(),
        "ea_app" | "origin" => "EA".into(),
        "ubisoft" => "Ubisoft".into(),
        "amazon" => "Amazon".into(),
        "battlenet" => "Battle.net".into(),
        "humblebundle" => "Humble Bundle".into(),
        "itchio" => "itch.io".into(),
        "rpcs3" => "RPCS3".into(),
        "pcsx2" => "PCSX2".into(),
        "shadps4" => "shadPS4".into(),
        "xemu" => "xemu".into(),
        "xenia" => "Xenia".into(),
        "dolphin" => "Dolphin".into(),
        "libretro" => "RetroArch".into(),
        "flatpak" => "Flatpak".into(),
        "" => String::new(),
        other => {
            let mut c = other.chars();
            c.next()
                .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_default()
        }
    }
}

pub fn hours_text(s: i64) -> String {
    if s < 60 {
        String::new()
    } else if s < 3600 {
        format!("{} min", s / 60)
    } else if s < 360_000 {
        let h = (s as f64 / 360.0).round() / 10.0;
        if h.fract() == 0.0 {
            format!("{h:.0} h")
        } else {
            format!("{h:.1} h")
        }
    } else {
        format!("{} h", (s as f64 / 3600.0).round())
    }
}

/// (year, month 1 to 12, day, hour, minute) of this place's clock
pub fn local(t: i64) -> (i32, u32, u32, u32, u32) {
    // SAFETY: localtime_r only writes the struct it is given
    unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        let t = t as libc::time_t;
        libc::localtime_r(&t, &mut tm);
        (
            tm.tm_year + 1900,
            tm.tm_mon as u32 + 1,
            tm.tm_mday as u32,
            tm.tm_hour as u32,
            tm.tm_min as u32,
        )
    }
}

/// Unix seconds now (the one clock, `lco_base::now`).
pub use lco_base::now;

/// days since 1970 of a day of the calendar
pub fn day_number(y: i32, m: u32, d: u32) -> i64 {
    let (y, m) = (y as i64 - (m <= 2) as i64, m as i64);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d as i64 - 1;
    era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
}

/// The English name of a month, 1 to 12 (what is outside is the nearest one): January
pub fn month_name(n: u32) -> &'static str {
    const M: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    M[(n.clamp(1, 12) - 1) as usize]
}

/// The weekday of a day of the calendar (Sakamoto's method), in English like the other words of the host.
pub fn weekday_name(y: i32, m: u32, d: u32) -> &'static str {
    const OFF: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    const DAYS: [&str; 7] = [
        "Sunday",
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
    ];
    let m = (m.clamp(1, 12) - 1) as usize;
    let y = if m < 2 { y - 1 } else { y };
    DAYS[((y + y / 4 - y / 100 + y / 400 + OFF[m] + d as i32).rem_euclid(7)) as usize]
}

pub fn played_text(t: Option<i64>) -> String {
    let Some(t) = t else { return String::new() };
    let (a, b) = (local(t), local(now()));
    let days = day_number(b.0, b.1, b.2) - day_number(a.0, a.1, a.2);
    match days {
        ..=0 => "Played today".into(),
        1 => "Played yesterday".into(),
        2..=6 => format!("Played {days} days ago"),
        7..=13 => "Played last week".into(),
        14..=30 => format!("Played {} weeks ago", days / 7),
        _ if a.0 == b.0 => format!("Played in {}", month_name(a.1)),
        _ => format!("Played in {} {}", month_name(a.1), a.0),
    }
}

fn sort_name(n: &str) -> String {
    n.to_lowercase()
}

/// The side of `Game.tile`, the small square picture of a game.
const TILE: u32 = 192;

/// a picture not higher than `h`
fn picture(p: &Path, h: u32) -> Option<image::RgbaImage> {
    let i = image::open(p).ok()?;
    if i.height() > h {
        // the small one is made from the large one, which goes before the copy
        let small = i.resize(u32::MAX, h, image::imageops::FilterType::CatmullRom);
        drop(i);
        return Some(small.into_rgba8());
    }
    Some(i.into_rgba8())
}

/// The small picture made of one that is no square cover: of an upright one its upper part.
fn square(i: &image::RgbaImage) -> Pixels {
    let (w, h) = i.dimensions();
    let s = w.min(h);
    let y = if h > w { (h - s) / 5 } else { (h - s) / 2 };
    // the view, not a copy of the square
    let cut = image::imageops::crop_imm(i, (w - s) / 2, y, s, s);
    let t = image::imageops::resize(&*cut, TILE, TILE, image::imageops::FilterType::Triangle);
    Pixels {
        w: TILE,
        h: TILE,
        px: t.into_raw(),
    }
}

/// The small picture made of a square cover, all of it.
fn square_tile(p: &Path) -> Option<Pixels> {
    let i = cut(decode(p).ok()?, Shape::Whole(TILE, TILE));
    let i = image::DynamicImage::ImageRgb8(i).into_rgba8();
    Some(Pixels {
        w: TILE,
        h: TILE,
        px: i.into_raw(),
    })
}

/// What becomes another word once Lutris' cover has changed.
pub fn mark(cover: Option<&Path>) -> String {
    let Some(m) = cover.and_then(|p| std::fs::metadata(p).ok()) else {
        return "0".into();
    };
    let t = m
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .unwrap_or_default();
    format!("{:x}x{:x}", t.as_nanos(), m.len())
}

/// a cover, not higher than it is shown
fn upright(p: &Path) -> Option<image::RgbaImage> {
    picture(p, 720)
}

/// a cover with its small picture: `small`, else one made of the cover
fn with_tile(i: image::RgbaImage, small: Option<Pixels>) -> Art {
    let tile = small.unwrap_or_else(|| square(&i));
    let (w, h) = i.dimensions();
    Art {
        cover: Some(Pixels {
            w,
            h,
            px: i.into_raw(),
        }),
        tile,
        generated: false,
    }
}

/// a cover and the tile made of it
pub fn cover(p: &Path) -> Option<Art> {
    upright(p).map(|i| with_tile(i, None))
}

/// no square cover is larger: so large they come
pub const SQUARE: u32 = 512;

/// The cover for a theme that shows squares, and the tile made of it: a square one as it is, an upright one as a whole.
pub fn square_cover(p: &Path) -> Option<Art> {
    let i = decode(p).ok()?;
    let side = i.height().min(SQUARE);
    let i = image::DynamicImage::ImageRgb8(cut(i, Shape::Whole(side, side))).into_rgba8();
    let tile = square(&i);
    Some(Art {
        cover: Some(Pixels {
            w: side,
            h: side,
            px: i.into_raw(),
        }),
        tile,
        generated: false,
    })
}

/// a game without any picture: a plain square, its colour from the name
fn plain(name: &str) -> Pixels {
    let k = name
        .bytes()
        .fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    let hue = [
        [86u8, 124, 150],
        [108, 136, 64],
        [148, 112, 74],
        [116, 96, 140],
        [70, 130, 120],
        [140, 88, 96],
    ][(k % 6) as usize];
    let mut px = Vec::with_capacity(192 * 192 * 4);
    for y in 0..192u32 {
        for _ in 0..192u32 {
            let f = 1.15 - 0.45 * y as f32 / 192.0;
            px.extend(hue.map(|v| (v as f32 * f).min(255.0) as u8));
            px.push(255);
        }
    }
    Pixels { w: 192, h: 192, px }
}

/// Where a game comes from: its service, else its runner.
pub(crate) fn source_of(g: &Game) -> String {
    if g.service.is_empty() {
        g.runner.clone()
    } else {
        g.service.clone()
    }
}

/// The categories a game shows: not the favourites and not those that start with a dot.
pub(crate) fn shown_categories(g: &Game) -> Vec<String> {
    g.categories
        .iter()
        .filter(|c| *c != "favorite" && !c.starts_with('.'))
        .cloned()
        .collect()
}

/// a game without a cover: its small picture is made of its icon, else it is a plain one
fn bare(name: &str, icon: Option<&Path>) -> Art {
    let own = icon.and_then(|p| picture(p, 256));
    Art {
        cover: None,
        generated: own.is_none(),
        tile: own.map_or_else(|| plain(name), |i| square(&i)),
    }
}

/// The folders of the covers that Lutris does not have, and which of them the theme shows.
#[derive(Clone, Copy)]
pub struct Covers<'a> {
    /// the large upright ones
    pub large: &'a Path,
    /// the square ones: every theme has its small pictures of them
    pub squares: &'a Path,
    /// the theme shows the games as squares: these are its covers, too
    pub square: bool,
    /// Steam's folders: what Steam itself shows of a game of its own that Lutris has no picture of
    pub steam: &'a [PathBuf],
}

/// The upright picture Steam keeps of a game, for one that Lutris has none of (it loads those of its own list only).
fn of_steam(g: &Game, roots: &[PathBuf]) -> Option<PathBuf> {
    (g.service == "steam" && !roots.is_empty())
        .then(|| g.service_id.trim().parse().ok())
        .flatten()
        .and_then(|app| lco_core::steam_names::upright_in(roots, app))
}

fn row(
    g: &Game,
    shown: Option<PathBuf>,
    icon: Option<PathBuf>,
    from: Covers<'_>,
    skip: bool,
) -> Row {
    let source = source_of(g);
    let mut no_large = None;
    let mut no_square = false;
    let art = (!skip).then(|| {
        let mark = mark(shown.as_deref());
        let large = cover_file(from.large, g.id, &g.slug, &mark);
        let own = square_file(from.squares, g.id, &g.slug);
        if from.square {
            if let Some(a) = own.and_then(|p| square_cover(&p)) {
                return a;
            }
            // until the square one comes, or for good: many a game has none
            no_square = true;
            let large = large.and_then(|p| square_cover(&p));
            let whole = large.or_else(|| shown.as_deref().and_then(square_cover));
            return whole.unwrap_or_else(|| bare(&g.name, icon.as_deref()));
        }
        let small = own.and_then(|p| square_tile(&p));
        no_square = small.is_none();
        let i = large.and_then(|p| upright(&p)).or_else(|| {
            let i = shown.as_deref().and_then(upright);
            no_large = Some(Cover { file: shown, mark });
            i
        });
        match (i, small) {
            (Some(i), small) => with_tile(i, small),
            (None, Some(tile)) => Art {
                cover: None,
                tile,
                generated: false,
            },
            (None, None) => bare(&g.name, icon.as_deref()),
        }
    });
    Row {
        id: g.id,
        key: g.id.to_string(),
        name: g.name.clone(),
        sort_name: sort_name(&g.name),
        slug: g.slug.clone(),
        runner: g.runner.clone(),
        runner_label: label_of(&g.runner),
        platform: g.platform.clone(),
        source_label: label_of(&source),
        service: g.service.clone(),
        appid: g.service_id.clone(),
        year: g.year,
        source,
        dir: g.directory.clone(),
        config: g.configpath.clone(),
        favourite: g.favorite,
        hidden: g.hidden,
        categories: shown_categories(g),
        last: g.lastplayed.filter(|t| *t > 0),
        seconds: (g.playtime_hours * 3600.0).round() as i64,
        new: g.is_new(
            std::time::UNIX_EPOCH
                .elapsed()
                .map_or(0, |d| d.as_secs() as i64),
        ),
        art,
        no_large,
        no_square,
        banner: Cover {
            file: None,
            mark: String::new(),
        },
    }
}

/// Reads the library. The games in `skip` have their pictures already.
pub fn load(
    paths: &LutrisPaths,
    from: Covers<'_>,
    skip: &BTreeSet<i64>,
) -> Result<(Vec<Row>, Vec<Game>), String> {
    let lib =
        Library::load(paths).map_err(|e| format!("Lutris' library could not be read: {e}"))?;
    let media = Media::new(paths.clone());
    let games: Vec<Game> = lib
        .games()
        .iter()
        .filter(|g| g.installed)
        .cloned()
        .collect();
    let mut jobs: Vec<_> = games
        .iter()
        .map(|g| {
            (
                g,
                media.cover(g).or_else(|| of_steam(g, from.steam)),
                media.icon(g),
                media.banner(g),
                skip.contains(&g.id),
            )
        })
        .collect();
    let per = jobs.len().div_ceil(8).max(1);
    let mut rows: Vec<Row> = vec![];
    std::thread::scope(|s| {
        let mut threads = vec![];
        while !jobs.is_empty() {
            let part: Vec<_> = jobs.drain(..per.min(jobs.len())).collect();
            threads.push(s.spawn(move || {
                part.into_iter()
                    .map(|(g, c, i, b, o)| Row {
                        banner: Cover {
                            mark: mark(b.as_deref()),
                            file: b.clone(),
                        },
                        ..row(g, c, i.or(b), from, o)
                    })
                    .collect::<Vec<_>>()
            }));
        }
        for t in threads {
            rows.extend(t.join().unwrap_or_default());
        }
    });
    rows.sort_by(|a, b| a.sort_name.cmp(&b.sort_name));
    Ok((rows, games))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_date_text_names_the_weekday_of_the_day() {
        assert_eq!(weekday_name(2026, 12, 8), "Tuesday");
        assert_eq!(weekday_name(2024, 2, 29), "Thursday");
        assert_eq!(weekday_name(2000, 1, 1), "Saturday");
        assert_eq!(month_name(12), "December");
        assert_eq!(month_name(0), "January");
        assert_eq!(month_name(13), "December");
    }

    fn paint(p: &Path, w: u32, h: u32) {
        image::RgbImage::from_pixel(w, h, image::Rgb([40, 90, 160]))
            .save(p)
            .expect("a picture");
    }
    fn size(r: &Row) -> Option<(u32, u32)> {
        let c = r.art.as_ref()?.cover.as_ref()?;
        Some((c.w, c.h))
    }
    #[test]
    fn a_game_of_steam_without_a_cover_shows_the_one_steam_has() {
        let d = std::env::temp_dir().join(format!("lco-nxe-steams-{}", std::process::id()));
        let root = d.join("Steam");
        let kept = root.join("appcache/librarycache/77");
        std::fs::create_dir_all(&kept).expect("a folder");
        let g = |service: &str, number: &str| Game {
            service: service.into(),
            service_id: number.into(),
            ..Game::default()
        };
        let roots = [root];
        paint(&kept.join("header.jpg"), 460, 215);
        assert_eq!(
            of_steam(&g("steam", "77"), &roots),
            None,
            "a wide one is no cover"
        );
        paint(&kept.join("library_600x900.jpg"), 300, 450);
        let own = Some(kept.join("library_600x900.jpg"));
        assert_eq!(of_steam(&g("steam", "77"), &roots), own);
        // of another store, or a number that is none
        assert_eq!(of_steam(&g("gog", "77"), &roots), None);
        assert_eq!(of_steam(&g("steam", ""), &roots), None);
        assert_eq!(of_steam(&g("steam", "77"), &[]), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_large_cover_is_shown_while_lutris_one_is_the_same() {
        let d = std::env::temp_dir().join(format!("lco-nxe-data-{}", std::process::id()));
        std::fs::create_dir_all(&d).expect("a folder");
        let lutris = d.join("x-lutris.jpg");
        paint(&lutris, 264, 352);
        let g = Game {
            id: 5,
            slug: "x".into(),
            name: "X".into(),
            ..Game::default()
        };
        let from = Covers {
            large: &d,
            squares: &d.join("squares"),
            square: false,
            steam: &[],
        };
        let read = |skip| row(&g, Some(lutris.clone()), None, from, skip);

        // not there: Lutris' own, and it is asked for
        let r = read(false);
        assert_eq!(size(&r), Some((264, 352)));
        let c = r.no_large.expect("is asked for");
        assert_eq!(c.file.as_ref(), Some(&lutris));
        let known = |c: char| c.is_ascii_alphanumeric();
        assert!(c.mark.len() <= 40 && c.mark.chars().all(known));

        // there, not larger than it is shown
        let large = d.join(format!("5-x-{}.jpg", c.mark));
        paint(&large, 600, 900);
        let r = read(false);
        assert_eq!(size(&r), Some((480, 720)));
        assert!(r.no_large.is_none());
        let r = read(true);
        assert!(r.art.is_none() && r.no_large.is_none() && !r.no_square);

        // a file that is no picture
        std::fs::write(&large, b"no").expect("written");
        assert_eq!(size(&read(false)), Some((264, 352)));
        paint(&large, 600, 900);

        // another cover was chosen in Lutris
        paint(&lutris, 300, 450);
        let t = std::time::SystemTime::now() + std::time::Duration::from_secs(9);
        let f = std::fs::File::options().write(true).open(&lutris);
        f.and_then(|f| f.set_modified(t)).expect("a later time");
        let r = read(false);
        assert_eq!(size(&r), Some((300, 450)));
        assert!(r.no_large.is_some_and(|n| n.mark != c.mark));

        // no cover in Lutris
        let r = row(&g, None, None, from, false);
        assert_eq!(r.no_large.map(|c| c.mark), Some("0".into()));
        assert!(r.art.is_some_and(|a| a.generated && a.cover.is_none()));
        paint(&d.join("5-x-0.jpg"), 660, 930);
        let r = row(&g, None, None, from, false);
        assert_eq!(size(&r).map(|s| s.1), Some(720));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The colour of a cover (`Pixels`) at a place, 0 to 1.
    fn at(r: &Row, x: f32, y: f32) -> [u8; 3] {
        let c = r.art.as_ref().and_then(|a| a.cover.as_ref()).expect("one");
        let (x, y) = ((c.w as f32 * x) as usize, (c.h as f32 * y) as usize);
        let i = (y * c.w as usize + x) * 4;
        [c.px[i], c.px[i + 1], c.px[i + 2]]
    }

    /// An upright cover: blue, with a red line at the top and at the foot.
    fn lined(p: &Path, w: u32, h: u32) {
        image::RgbImage::from_fn(w, h, |_, y| {
            let line = y < h / 10 || y >= h - h / 10;
            image::Rgb(if line { [220, 20, 20] } else { [40, 90, 160] })
        })
        .save(p)
        .expect("a picture");
    }

    #[test]
    fn the_small_picture_is_the_square_cover_and_the_cover_stays_upright() {
        let d = std::env::temp_dir().join(format!("lco-nxe-small-{}", std::process::id()));
        let (large, squares) = (d.join("large"), d.join("squares"));
        for d in [&large, &squares] {
            std::fs::create_dir_all(d).expect("a folder");
        }
        let lutris = d.join("x-lutris.jpg");
        lined(&lutris, 264, 352);
        let g = Game {
            id: 5,
            slug: "x".into(),
            name: "X".into(),
            ..Game::default()
        };
        let from = Covers {
            large: &large,
            squares: &squares,
            square: false,
            steam: &[],
        };
        let read = |shown: Option<&PathBuf>| row(&g, shown.cloned(), None, from, false);
        // the middle of the small one, and its foot
        let small = |r: &Row| {
            let t = &r.art.as_ref().expect("pictures").tile;
            assert_eq!((t.w, t.h), (192, 192));
            [96, 188].map(|y| {
                let i = (y * 192 + 96) * 4;
                [t.px[i], t.px[i + 1], t.px[i + 2]]
            })
        };
        let green = |c: [u8; 3]| c[1] > 150 && c[0] < 60 && c[2] < 60;
        let red = |c: [u8; 3]| c[0] > 180 && c[2] < 60;

        // no square: the upper part of the upright one, and the square is asked for
        let r = read(Some(&lutris));
        assert_eq!(size(&r), Some((264, 352)));
        assert!(r.no_square && r.no_large.is_some());
        assert!(small(&r).iter().all(|c| !green(*c) && !red(*c)));

        // it is there: all of it is the small one, and the cover is the upright one as before
        let mut i = image::RgbImage::from_pixel(512, 512, image::Rgb([20, 200, 20]));
        for (_, _, p) in i.enumerate_pixels_mut().filter(|(_, y, _)| *y > 480) {
            *p = image::Rgb([220, 20, 20]);
        }
        i.save(squares.join("5-x.jpg")).expect("a picture");
        let r = read(Some(&lutris));
        assert_eq!(size(&r), Some((264, 352)));
        assert!(!r.no_square && r.no_large.is_some());
        let [middle, foot] = small(&r);
        assert!(green(middle) && red(foot), "{middle:?} {foot:?}");
        lined(
            &large.join(format!("5-x-{}.jpg", mark(Some(&lutris)))),
            660,
            930,
        );
        let r = read(Some(&lutris));
        assert_eq!(size(&r).map(|s| s.1), Some(720));
        assert!(!r.no_square && r.no_large.is_none() && green(small(&r)[0]));

        // a game without a cover has it, too, and no colour made up for it
        let r = read(None);
        assert_eq!(size(&r), None);
        assert!(green(small(&r)[0]) && !r.art.expect("pictures").generated);

        // a file that is no picture
        std::fs::write(squares.join("5-x.jpg"), b"no").expect("written");
        let r = read(Some(&lutris));
        assert!(r.no_square && !green(small(&r)[0]));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_theme_with_square_covers_gets_squares_and_never_a_cut_cover() {
        let d = std::env::temp_dir().join(format!("lco-nxe-squares-{}", std::process::id()));
        let (large, squares) = (d.join("large"), d.join("squares"));
        for d in [&large, &squares] {
            std::fs::create_dir_all(d).expect("a folder");
        }
        let lutris = d.join("x-lutris.jpg");
        lined(&lutris, 264, 352);
        let g = Game {
            id: 5,
            slug: "x".into(),
            name: "X".into(),
            ..Game::default()
        };
        let from = Covers {
            large: &large,
            squares: &squares,
            square: true,
            steam: &[],
        };
        let read = || row(&g, Some(lutris.clone()), None, from, false);
        let red = |c: [u8; 3]| c[0] > 180 && c[2] < 60;
        let whole = |r: &Row| {
            assert!(red(at(r, 0.5, 0.03)) && red(at(r, 0.5, 0.97)), "it is cut");
            // beside it: the same colours, darker
            let c = at(r, 0.03, 0.5);
            assert!(c[2] > c[0] && c[2] < 110, "{c:?}");
        };

        // no square: Lutris' own cover as a whole, and the square is asked for
        let r = read();
        assert_eq!(size(&r), Some((352, 352)));
        whole(&r);
        // (the upright one only if there turns out to be no square)
        assert!(r.no_square && r.no_large.is_none());
        // a large upright one that was fetched for another theme
        let mark = mark(Some(&lutris));
        lined(&large.join(format!("5-x-{mark}.jpg")), 660, 930);
        let r = read();
        assert_eq!(size(&r), Some((SQUARE, SQUARE)));
        whole(&r);
        assert!(r.no_square);

        // the square one
        paint(&squares.join("5-x.jpg"), 512, 512);
        let r = read();
        assert_eq!(size(&r), Some((512, 512)));
        assert!(!red(at(&r, 0.5, 0.03)) && !r.no_square);
        let tile = r.art.map(|a| (a.tile.w, a.tile.h, a.generated));
        assert_eq!(tile, Some((192, 192, false)));

        // it stays whatever cover Lutris has, and without one
        lined(&lutris, 300, 450);
        assert_eq!(size(&read()), Some((512, 512)));
        assert!(!red(at(&read(), 0.5, 0.03)));
        let bare = || row(&g, None, None, from, false);
        assert_eq!(size(&bare()), Some((512, 512)));

        // a game without any cover
        std::fs::remove_file(squares.join("5-x.jpg")).expect("it was there");
        let r = bare();
        assert!(r.art.is_some_and(|a| a.generated && a.cover.is_none()));
        assert!(r.no_square && r.no_large.is_none());
        let _ = std::fs::remove_dir_all(&d);
    }
}
