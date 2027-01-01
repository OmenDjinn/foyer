//! What the guide tests share.

use lco_core::guide::{GuideContext, GuideMotion, GuideSnapshot, RunningFacts, SnapGame, SnapRow};
use lco_core::guide_cards::Card;
use lco_core::share::{Facts, Recorder, Status};
use lco_overlay::preview::{Preview, PreviewData};
use slint::Model;
use slint_interpreter::Value;
use std::path::{Path, PathBuf};

/// Enabled rows from (id, label) pairs.
#[allow(dead_code)]
pub fn rows(v: &[(&str, &str)]) -> Vec<SnapRow> {
    v.iter()
        .map(|(i, l)| SnapRow {
            id: i.to_string(),
            label: l.to_string(),
            enabled: true,
            hint: String::new(),
        })
        .collect()
}

/// The ids of a list of `GuideMenu`, as the host wrote it.
#[allow(dead_code)]
pub fn ids(p: &Preview, list: &str) -> Vec<String> {
    let Some(Value::Model(m)) = p.global_value("GuideMenu", list) else {
        panic!("GuideMenu.{list} is no list");
    };
    m.iter().map(|r| word(&r, "id")).collect()
}

/// A text of a struct, "" without it.
#[allow(dead_code)]
pub fn word(v: &Value, field: &str) -> String {
    let Value::Struct(s) = v else {
        return String::new();
    };
    match s.get_field(field) {
        Some(Value::String(t)) => t.to_string(),
        _ => String::new(),
    }
}

#[allow(dead_code)]
pub fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A picture with something in every pixel: one pixel beside its place shows.
#[allow(dead_code)]
pub fn picture(dir: &Path, name: &str, w: u32, h: u32) -> PathBuf {
    let mut n = 0x2545_f491u32 ^ (w << 12) ^ h;
    let img = image::RgbImage::from_fn(w, h, |x, y| {
        n ^= n << 13;
        n ^= n >> 17;
        n ^= n << 5;
        let r = (n & 0x3f) as u8;
        image::Rgb([
            40 + r + (x * 90 / w) as u8,
            60 + (r >> 1) + (y * 90 / h) as u8,
            90 + (n >> 8 & 0x3f) as u8,
        ])
    });
    let p = dir.join(name);
    img.save(&p).unwrap();
    p
}

#[allow(dead_code)]
pub fn game(id: &str, name: &str, art: Option<&Path>) -> SnapGame {
    SnapGame {
        id: id.into(),
        uuid: format!("uuid-{id}"),
        name: name.into(),
        thumbnail: art.map(Path::to_path_buf),
        cover: None,
    }
}

#[allow(dead_code)]
pub fn data(name: &str, art: Option<&Path>, share: bool, motion: GuideMotion) -> PreviewData {
    let share = share.then(|| Facts {
        recorder: Recorder::Running(Status {
            paused: false,
            recording: false,
            recording_seconds: 0.0,
            recorded_seconds: 600.0,
            replay_seconds: 630.0,
        }),
        kept_seconds: 600,
        socket: "/nonexistent/gsr.sock".into(),
        game_name: name.into(),
        pictures: "/nonexistent/p".into(),
        videos: "/nonexistent/v".into(),
        output: "DP-1".into(),
        program: "/usr/bin/true".into(),
    });
    let snapshot = GuideSnapshot {
        version: lco_core::guide::FORMAT_VERSION,
        profile_name: "Sam".into(),
        user_rows: rows(&[
            ("nav.profile", "Profile"),
            ("nav.home", "Home"),
            ("nav.search", "Search"),
        ]),
        settings_rows: rows(&[("nav.settings", "Settings")]),
        favourites: vec![game("2", "Celeste", art), game("3", "Hades", art)],
        recent: vec![
            game("1", name, art),
            game("4", "Tunic", art),
            game("5", "Inside", art),
        ],
        running: Some(RunningFacts {
            uuid: Default::default(),
            id: "1".into(),
            name: name.into(),
            can_stop: true,
        }),
        context: GuideContext::InGame,
        portrait: None,
        running_thumbnail: art.map(Path::to_path_buf),
        running_wide: None,
        power_rows: None,
        motion,
        page: String::new(),
        share,
    };
    PreviewData {
        game: Some((name.into(), true)),
        snapshot: Some(snapshot),
        pads: 1,
        family: "xbox".into(),
    }
}

#[allow(dead_code)]
pub fn card(id: &str, kind: &str, title: &str, picture: Option<&Path>) -> Card {
    Card {
        id: id.into(),
        kind: kind.into(),
        head: "Head".into(),
        title: title.into(),
        line: "Line".into(),
        icon: "play".into(),
        picture: picture.map(Path::to_path_buf),
        key: "1".into(),
        ..Default::default()
    }
}

#[allow(dead_code)]
pub fn own_back(p: &Preview) -> bool {
    matches!(
        p.component().get_property("own-back"),
        Ok(Value::Bool(true))
    )
}

/// One press, nothing of it drawn yet. The names of API 1.49 come from the button itself, as in the overlay's loop.
#[allow(dead_code)]
pub fn touch(p: &Preview, key: &str) {
    match key {
        "view" => p.button(0x13a),
        "lt" => p.button(0x138),
        "rt" => p.button(0x139),
        _ => p.key(key),
    }
}

/// Presses, one after the other, each played out.
#[allow(dead_code)]
pub fn press(p: &mut Preview, keys: &str) {
    for k in keys.split(' ') {
        touch(p, k);
        p.settle();
    }
}

#[allow(dead_code)]
pub fn at(p: &Preview) -> String {
    p.cursor().1
}

/// The guide of one of our looks over a game.
#[allow(dead_code)]
pub fn guide_of(look: &str, w: u32, h: u32, d: PreviewData) -> Preview {
    let style = repo().join(format!("themes/{look}/overlay/overlay.slint"));
    let mut p = Preview::with_lib(&style, Some(&repo().join("themes/lco")), w, h, d)
        .unwrap_or_else(|e| panic!("the guide of {look}: {e}"));
    p.settle();
    p
}

/// The frame as it is, and beside the test for who looks.
#[allow(dead_code)]
pub fn seen(p: &mut Preview, name: &str, dir: &Path) -> image::RgbaImage {
    p.settle();
    let f = dir.join(format!("{name}.png"));
    p.save_rgba(&f).unwrap();
    if let Some(keep) = std::env::var_os("LCO_OVERLAY_PNG_DIR") {
        std::fs::create_dir_all(&keep).unwrap();
        std::fs::copy(&f, Path::new(&keep).join(format!("{name}.png"))).unwrap();
    }
    image::open(&f).unwrap().to_rgba8()
}

/// Whether `made` stands in `frame` with its upper left corner at (x, y) or one pixel beside it (what a place between two
/// pixels is rounded to), pixel for pixel in the part (x, y, w, h) of it that nothing covers.
#[allow(dead_code)]
pub fn stands(
    frame: &image::RgbaImage,
    made: &image::RgbImage,
    x: f32,
    y: f32,
    part: (u32, u32, u32, u32),
) -> bool {
    let (px, py, pw, ph) = part;
    let near = |v: f32| [v.floor() as i64, v.floor() as i64 + 1, v.floor() as i64 - 1];
    near(x).iter().any(|ox| {
        near(y).iter().any(|oy| {
            (py..py + ph).all(|j| {
                (px..px + pw).all(|i| {
                    let (fx, fy) = (ox + i as i64, oy + j as i64);
                    if fx < 0 || fy < 0 || fx >= frame.width() as i64 || fy >= frame.height() as i64
                    {
                        return false;
                    }
                    let a = frame.get_pixel(fx as u32, fy as u32).0;
                    let b = made.get_pixel(i, j).0;
                    a[3] == 255 && (0..3).all(|c| a[c].abs_diff(b[c]) <= 1)
                })
            })
        })
    })
}
