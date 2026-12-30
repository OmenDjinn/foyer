//! Draws a theme's guide over a game without a screen, for whoever builds one: the window, the renderer and the data are the
//! overlay's own (`lco_overlay::preview`). SPDX-License-Identifier: GPL-3.0-only
//!
//!   guide_look --style themes/x/overlay/overlay.slint --lib themes/lco --out DIR [--size 1920x1080] [--family xbox]
//!              [--snapshot snapshot.json] [--cards cards.json] [--notices notices.json] [--behind game.png] STEP ...
//!
//! The files are those of the console (`lco_core::guide::GuideSnapshot`, `lco_core::guide_cards::CardsFile`,
//! `lco_core::notices::Book`). Steps:
//!   up down left right a b x y lb rb start   a press; what moves is played out before the next step
//!   +up +down ...                            the same, and the next step does not wait
//!   shot:NAME                                NAME.png in the folder of --out
//!   burst:NAME:COUNT:MS                      COUNT pictures, MS apart, while it moves
//!   time:NAME                                plays out what moves and says how long the frames took to draw
//!   watch:NAME:MS                            the same for this long, for what never ends (a light that runs round)
//!   wait:MS                                  lets time pass
//!   on:TAB:ROW  open  close                  `open-on`; the guide anew; the guide closes (not played out)
//!   strip:N:AT  grown:N:AT:STATE:PART  gmenu:0|1  trim:STATE   the captures of the Share tab
//!   levels:0|1[:muted]  drop:0|1             the small menus of Volume and brightness and of Save gameplay
//!   menu:power.menu  menu:hot.card           that of the row Power, of the card at the foot: it opens, or closes again
//!   page:controllers|profiles|template       the host's own pages
//!   row:N                                    the bar on this row of it
//!   quit  power:restart|shutdown  ask:0|1  askoff   the question before it, the answer in front
//!   web:FILE  key:NAME                       the web browser's bar with this state; a press in it
//!   webkeys:FILE  webstrip:FILE:0|1          the keyboard of a field of the page; its row of tabs (1: Y is held)
//!   cards:FILE  nocards                      other cards while it is open
//!   textsize:F                               the text size the user has chosen, 1 = as it was designed
//!   told:FILE  nottold                       another list of what came by itself (Toasts.history), or none
//!   notice:KIND:HEAD:TEXT[:PICTURE]  nonotice   a notice pops up, or goes
//!   machine:PERCENT:KIND:LEVEL[:charging]    the computer's battery (-1: none) and network (wifi 0 to 3, cable, none)
//!   hover:X:Y  click:X:Y                     the mouse
//!   say:Global.member  events  cursor        prints it
use lco_core::guide::{GuideSnapshot, Notice, PowerAction, Strip};
use lco_core::guide_cards::{self as gc, Card, CardsFile};
use lco_core::hot;
use lco_core::notices::Book;
use lco_desktop::machine::Machine;
use lco_overlay::preview::{Drawn, OwnPage, Preview, PreviewData};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

struct Opts {
    style: PathBuf,
    lib: Option<PathBuf>,
    out: PathBuf,
    size: (u32, u32),
    family: String,
    snapshot: Option<PathBuf>,
    cards: Option<PathBuf>,
    notices: Option<PathBuf>,
    behind: Option<PathBuf>,
    steps: Vec<String>,
}

fn opts() -> Result<Opts, String> {
    let mut o = Opts {
        style: PathBuf::new(),
        lib: None,
        out: "guide-look".into(),
        size: (1920, 1080),
        family: "xbox".into(),
        snapshot: None,
        cards: None,
        notices: None,
        behind: None,
        steps: vec![],
    };
    let mut a = std::env::args().skip(1);
    while let Some(k) = a.next() {
        let mut v = || a.next().ok_or(format!("{k} needs a value"));
        match k.as_str() {
            "--style" => o.style = v()?.into(),
            "--lib" => o.lib = Some(v()?.into()),
            "--out" => o.out = v()?.into(),
            "--family" => o.family = v()?,
            "--snapshot" => o.snapshot = Some(v()?.into()),
            "--cards" => o.cards = Some(v()?.into()),
            "--notices" => o.notices = Some(v()?.into()),
            "--behind" => o.behind = Some(v()?.into()),
            "--size" => {
                let s = v()?;
                let (w, h) = s.split_once('x').ok_or("--size WxH")?;
                o.size = (
                    w.parse().map_err(|_| "--size WxH")?,
                    h.parse().map_err(|_| "--size WxH")?,
                );
            }
            _ if k.starts_with("--") => return Err(format!("unknown option {k}")),
            _ => o.steps.push(k),
        }
    }
    if o.style.as_os_str().is_empty() {
        return Err("--style is missing (see the head of this file)".into());
    }
    // the files a style names are looked for from its own place
    let whole = |p: &Path| std::path::absolute(p).unwrap_or_else(|_| p.into());
    (o.style, o.lib) = (whole(&o.style), o.lib.as_deref().map(whole));
    Ok(o)
}

/// The cards of a file, with the game that runs in front as the overlay puts it.
fn cards(file: &Path, snap: Option<&GuideSnapshot>) -> Result<Vec<Card>, String> {
    let f = CardsFile::read(file).map_err(|e| e.to_string())?;
    let running = snap.and_then(|s| s.running.as_ref());
    let own = running.map(|r| Card {
        picture: f.picture.clone(),
        wide: f.wide.clone(),
        ..gc::playing(r, Some(72 * 60), f.played_s)
    });
    Ok(gc::arrange(own, &f.cards))
}

/// Saves the picture over the game's, or as [`Preview::save_png`] does.
fn shot(p: &Preview, o: &Opts, behind: Option<&image::RgbaImage>, name: &str) {
    let to = o.out.join(format!("{name}.png"));
    let r = match behind {
        None => p.save_png(&to),
        Some(b) => p.save_rgba(&to).and_then(|()| {
            let mut img = b.clone();
            let top = image::open(&to).map_err(|e| e.to_string())?.to_rgba8();
            image::imageops::overlay(&mut img, &top, 0, 0);
            img.save(&to).map_err(|e| e.to_string())
        }),
    };
    if let Err(e) = r {
        eprintln!("{}: {e}", to.display());
    }
}

/// A volume, a brightness and a game that plays something.
fn sound(muted: bool) -> hot::State {
    hot::State {
        volume: Some(hot::Level { pct: 65, muted }),
        brightness: Some(80),
        game: hot::GameSound::Level(100),
        mangohud: hot::Hud::Shown(true),
        presentmon: hot::Hud::Shown(false),
    }
}

fn times(name: &str, l: &[Drawn]) {
    let mut ms: Vec<f64> = l.iter().map(|d| d.time.as_secs_f64() * 1000.0).collect();
    ms.sort_by(f64::total_cmp);
    let all: f64 = ms.iter().sum();
    let n = ms.len().max(1);
    let worst = ms.last().copied().unwrap_or(0.0);
    let px = l.iter().map(|d| d.pixels).max().unwrap_or(0);
    println!(
        "{name}: {} frames, mean {:.1} ms, worst {worst:.1} ms, most pixels in one {px}",
        ms.len(),
        all / n as f64
    );
}

fn run(o: &Opts) -> Result<(), String> {
    let snap = match &o.snapshot {
        Some(f) => Some(GuideSnapshot::read(f).map_err(|e| e.to_string())?),
        None => None,
    };
    let told = match &o.cards {
        Some(f) => cards(f, snap.as_ref())?,
        None => vec![],
    };
    let running = snap.as_ref().and_then(|s| s.running.clone());
    let data = PreviewData {
        game: running.map(|r| (r.name, r.can_stop)),
        snapshot: snap.clone(),
        pads: 1,
        family: o.family.clone(),
    };
    let behind = o.behind.as_ref().map(|f| {
        let i = image::open(f).expect("the picture behind");
        i.resize_to_fill(o.size.0, o.size.1, image::imageops::FilterType::Triangle)
            .to_rgba8()
    });
    let t = Instant::now();
    let mut p = Preview::with_lib(&o.style, o.lib.as_deref(), o.size.0, o.size.1, data)?;
    p.cards(told);
    if let Some(f) = &o.notices {
        p.told(Book::read(f));
    }
    if snap.is_some() {
        p.levels(sound(false), false);
    }
    p.follow_hints();
    p.reopen();
    println!("ready in {} ms", t.elapsed().as_millis());
    // the first step may be a burst or a time of the opening
    let mut waits =
        !matches!(o.steps.first(), Some(s) if s.starts_with("burst") || s.starts_with("time"));
    let mut web = false;
    let mut set = lco_core::guide_params::Params::new();
    for step in &o.steps {
        let w: Vec<&str> = step.split(':').collect();
        let int = |i: usize| w.get(i).and_then(|x| x.parse::<i32>().ok()).unwrap_or(0);
        let real = |i: usize| w.get(i).and_then(|x| x.parse::<f32>().ok()).unwrap_or(0.0);
        let word = |i: usize| w.get(i).copied().unwrap_or("");
        let on = |i: usize| word(i) == "1";
        let moves = matches!(w[0], "burst" | "time" | "watch" | "wait");
        if waits && !moves {
            p.settle();
        }
        waits = !step.starts_with('+');
        match w[0].trim_start_matches('+') {
            k @ ("up" | "down" | "left" | "right" | "lb" | "rb" | "start" | "view") => p.key(k),
            "a" => p.key("activate"),
            "b" => p.key("back"),
            "x" => p.key("secondary"),
            "y" => p.key("tertiary"),
            "shot" => shot(&p, o, behind.as_ref(), word(1)),
            "burst" => {
                let start = Instant::now();
                for i in 0..int(2) {
                    let due = Duration::from_millis((i * int(3)) as u64);
                    while start.elapsed() < due {
                        p.render();
                        std::thread::sleep(Duration::from_millis(2));
                    }
                    p.render();
                    shot(&p, o, behind.as_ref(), &format!("{}-{i:02}", word(1)));
                }
            }
            "time" => {
                let l = p.play();
                times(word(1), &l);
            }
            "watch" => {
                let end = Instant::now() + Duration::from_millis(int(2) as u64);
                let mut l = vec![];
                while Instant::now() < end {
                    l.extend(p.render());
                    std::thread::sleep(Duration::from_millis(8));
                }
                times(word(1), &l);
            }
            "wait" => {
                let end = Instant::now() + Duration::from_millis(int(1) as u64);
                while Instant::now() < end {
                    p.render();
                    std::thread::sleep(Duration::from_millis(8));
                }
            }
            "on" => p.open_on(int(1), int(2)),
            // as the overlay does it: the globals again, the view at its beginning, then open
            "open" => {
                p.resize(o.size.0, o.size.1);
                p.reopen();
            }
            "close" => p.shut(),
            "strip" => p.captures_strip(int(1) as usize, int(2) as usize),
            "grown" => {
                let state = match word(3) {
                    "playing" => "playing",
                    "paused" => "paused",
                    "ended" => "ended",
                    "failed" => "failed",
                    _ => "poster",
                };
                p.captures_grown(int(1) as usize, int(2) as usize, state, real(4), "");
            }
            "gmenu" => p.captures_menu(on(1)),
            "trim" => {
                let state = match word(1) {
                    "start" => "start",
                    "end" => "end",
                    "save" => "save",
                    _ => "saving",
                };
                p.captures_trim(state, 0.2, 0.7, 0.45);
            }
            "levels" => {
                p.levels(sound(word(2) == "muted"), on(1));
            }
            "menu" => {
                p.small_menu(word(1));
            }
            "drop" => p.share_drop(on(1)),
            "page" => p.page(match word(1) {
                "profiles" => OwnPage::Profiles,
                "template" => OwnPage::Template,
                _ => OwnPage::Controllers,
            }),
            "row" => p.page_row(int(1) as usize),
            "quit" => p.quit_confirm(),
            "power" if word(1) == "restart" => p.power_confirm(PowerAction::Restart),
            "power" => p.power_confirm(PowerAction::Shutdown),
            "ask" => p.ask_select(int(1)),
            "askoff" => p.ui_ask_off(),
            "web" => p.web_bar(Path::new(word(1))),
            "webkeys" => p.web_page_keys(Path::new(word(1))),
            "webstrip" => p.web_strip(Path::new(word(1)), Strip::new(true, on(2))),
            "key" => {
                p.web_press(word(1));
            }
            // "order:4": the guide's Controllers page with this many made-up controllers ("order:0" none)
            "order" => {
                let n: usize = word(1).parse().unwrap_or(0);
                let made: Vec<_> = (0..n)
                    .map(|i| (format!("1209:0001@fake{i}"), format!("Pad {}", i + 1)))
                    .collect();
                let pads: Vec<_> = made
                    .iter()
                    .map(|(k, n)| (k.as_str(), n.as_str(), true))
                    .collect();
                p.page_of(lco_overlay::preview::OwnPage::Controllers, &pads);
            }
            // "pads:95:20+:8": made-up controllers with these batteries ("+" charges); "pads" alone: none
            "pads" => {
                let seen: Vec<_> = step
                    .split(':')
                    .skip(1)
                    .enumerate()
                    .filter_map(|(i, v)| {
                        let mut b = lco_desktop::pad_battery::Battery::at(
                            v.trim_end_matches('+').parse().ok()?,
                        );
                        b.charging = v.ends_with('+');
                        Some(lco_desktop::pad_battery::PadSeen {
                            key: format!("1209:0001@fake{i}"),
                            node: String::new(),
                            name: format!("Pad {}", i + 1),
                            battery: Some(b),
                            model: String::new(),
                            last: i == 0,
                        })
                    })
                    .collect();
                p.batteries(&seen)
            }
            "cards" => p.cards(cards(Path::new(word(1)), snap.as_ref())?),
            "nocards" => p.cards(vec![]),
            "told" => p.told(Book::read(Path::new(word(1)))),
            "nottold" => p.told(Book::default()),
            "notice" => p.notice(Some(&Notice {
                head: word(2).into(),
                picture: Some(word(4)).filter(|f| !f.is_empty()).map(PathBuf::from),
                ..Notice::new(word(3), "", word(1), 5000)
            })),
            "nonotice" => p.notice(None),
            // what the user has set in the theme: "param:contrast:true"
            "param" => {
                set.insert(word(1).to_string(), word(2).to_string());
                p.params(set.clone());
            }
            "textsize" => p.text_size(real(1).into()),
            "machine" => p.machine(&Machine {
                battery_pct: int(1),
                charging: word(4) == "charging",
                net_kind: match word(2) {
                    "wifi" => "wifi",
                    "cable" => "cable",
                    "none" => "none",
                    _ => "",
                },
                net_level: int(3),
            }),
            "hover" => p.hover(real(1), real(2)),
            "click" => p.click(real(1), real(2)),
            "say" => {
                let (g, m) = word(1).split_once('.').unwrap_or((word(1), ""));
                println!("{} = {:?}", word(1), p.global_value(g, m));
            }
            "events" => println!("events: {:?}", p.take_events()),
            "cursor" => println!("cursor: {:?}", p.cursor()),
            _ => return Err(format!("unknown step {step}")),
        }
        p.follow_told();
        // (the browser's bar has prompts of its own)
        web |= w[0].starts_with("web");
        if !web && w[0] != "shot" && !moves && !matches!(w[0], "quit" | "power" | "ask") {
            p.follow_hints();
        }
    }
    Ok(())
}

fn main() {
    if let Err(e) = opts().and_then(|o| run(&o)) {
        eprintln!("guide_look: {e}");
        std::process::exit(1);
    }
}
