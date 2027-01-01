//! The overlay's GuideView drawn without Wayland, for the render tests and the timings: the same
//! window, renderer, canvas and damage as the real surface, into memory instead of wl_shm.

use crate::globals::{CapturesWriter, Data, Pictures};
use crate::menu::{self, Menu, Page};
use crate::pad::Act;
use crate::style::{Ask, AskGame, Style};
use crate::surface::{self, Bgra, Rect};
use lco_core::captures;
use lco_core::guide::{GuideSnapshot, RunningFacts};
use lco_core::guide_pictures::Shape;
use lco_core::notices::{self, Book};
use lco_core::share;
use lco_core::share_tab::{self, Item, Pixels, View};
use lco_desktop::machine::Machine;
use slint::platform::software_renderer::MinimalSoftwareWindow;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// What the overlay is told when it opens.
pub struct PreviewData {
    /// (name, can stop) of the game in front.
    pub game: Option<(String, bool)>,
    pub snapshot: Option<GuideSnapshot>,
    /// Pads found (the Controllers row shows with some).
    pub pads: usize,
    /// "xbox" or "playstation".
    pub family: String,
}

impl PreviewData {
    /// The game in front. The one the snapshot's facts are about keeps its id, and with it its picture.
    fn running(&self) -> Option<RunningFacts> {
        let (name, can_stop) = self.game.clone()?;
        let told = self.snapshot.as_ref().and_then(|s| s.running.clone());
        let (uuid, id) = match told.filter(|r| r.name == name) {
            Some(r) => (r.uuid, r.id),
            None => (Default::default(), "1".into()),
        };
        Some(RunningFacts {
            uuid,
            id,
            name,
            can_stop,
        })
    }
}

/// The overlay's own pages.
#[derive(Debug, Clone, Copy)]
pub enum OwnPage {
    Controllers,
    /// The layout profiles of Player 1.
    Profiles,
    /// What a new profile for Player 1 starts from.
    Template,
}

/// The made-up clips of the preview run this long, in seconds.
const MADE_UP_CLIP_S: f64 = 30.0;

fn made_up_time(progress: f32) -> String {
    format!(
        "{} / {}",
        share::clock(f64::from(progress) * MADE_UP_CLIP_S),
        share::clock(MADE_UP_CLIP_S)
    )
}

/// A picture that shows how it was scaled: a colour of its own, a white frame and a diagonal.
fn made_up_picture(w: u32, h: u32, n: usize) -> Pixels {
    const COLOURS: [[u8; 3]; 6] = [
        [170, 60, 50],
        [50, 120, 180],
        [60, 140, 70],
        [160, 120, 40],
        [110, 70, 160],
        [40, 140, 140],
    ];
    let c = COLOURS[n % COLOURS.len()];
    let edge = (h / 40).max(2);
    let mut rgba = Vec::with_capacity(w as usize * h as usize * 4);
    for y in 0..h {
        for x in 0..w {
            let frame = x < edge || y < edge || x >= w - edge || y >= h - edge;
            let diagonal = (x * h / w.max(1)).abs_diff(y) < edge;
            let shade = 120 + 135 * y / h.max(1);
            let px = if frame || diagonal {
                [235, 235, 235]
            } else {
                c.map(|v| (u32::from(v) * shade / 200).min(255) as u8)
            };
            rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
        }
    }
    Pixels { w, h, rgba }
}

/// Card `i` of a made-up strip, newest first; its picture is `size` large, for a theme that says so.
fn made_up_item(i: usize, size: Option<(u32, u32)>) -> Item {
    let shot = i % 3 == 1;
    let (w, h) = size.unwrap_or([(320, 180), (420, 180), (320, 240)][i % 3]);
    let when = format!("Today 23:{:02}", 57usize.saturating_sub(i * 7));
    let length = if shot {
        String::new()
    } else {
        share::clock(MADE_UP_CLIP_S)
    };
    let line = if shot {
        when.clone()
    } else {
        format!("{when} \u{b7} {length}")
    };
    Item {
        id: format!("capture-{i}"),
        kind: if shot { "shot" } else { "clip" },
        title: "Halo Infinite".into(),
        line,
        length_text: length,
        when_text: when,
        thumb: Some(Arc::new(made_up_picture(w, h, i))),
    }
}

/// Where the parts of the confirm stand, in pixels of the window.
#[derive(Debug, Clone, Copy)]
pub struct AskGeometry {
    pub name_top: f32,
    pub name_bottom: f32,
    pub warn_top: f32,
    pub warn_bottom: f32,
    /// the top of the first button's row
    pub rows_top: f32,
    pub picture_top: f32,
    pub picture_bottom: f32,
    pub slab_top: f32,
    pub slab_bottom: f32,
    pub name_lines: i32,
    pub warn_lines: i32,
}

/// One drawn frame.
pub struct Drawn {
    pub time: Duration,
    pub rects: Vec<(i32, i32, i32, i32)>,
    pub pixels: u64,
}

pub struct Preview {
    window: Rc<MinimalSoftwareWindow>,
    ui: Style,
    menu: Menu,
    data: Data,
    /// how large the theme draws the pictures (1.49)
    pics: Pictures,
    snap: Option<GuideSnapshot>,
    family: String,
    canvas: Vec<Bgra>,
    size: (u32, u32),
    current: usize,
    web: Option<crate::web::Bar>,
    strip: Option<crate::web::StripView>,
    captures: CapturesWriter,
    cards: crate::cards::List,
    /// what came by itself (1.49)
    told: Book,
    /// the user's friends on Steam (1.60), once they were opened
    chat: Option<crate::friends::Chat>,
    /// what [`Preview::captures_strip`] and its kin seeded last
    view: View,
    picture: Option<Arc<Pixels>>,
}

impl Preview {
    /// The theme's GuideView from the style file `style`, at `w` x `h`. Once per thread.
    pub fn new(style: &Path, w: u32, h: u32, d: PreviewData) -> Result<Preview, String> {
        Self::with_lib(style, None, w, h, d)
    }

    /// The same for a theme that has no `../lib/lco` beside it: `lib` is the folder of `@lco` (`--lib` of the overlay).
    pub fn with_lib(
        style: &Path,
        lib: Option<&Path>,
        w: u32,
        h: u32,
        d: PreviewData,
    ) -> Result<Preview, String> {
        let window = surface::install_platform().map_err(|e| e.to_string())?;
        let ui = Style::load_guide(style, lib)?;
        // tests and previews keep nothing in the user's runtime folder
        ui.no_word_cache();
        let menu = Menu::new(d.game.as_ref().is_some_and(|g| g.1));
        let facts = d.running();
        let pics = Pictures::of(ui.theme(), (w, h), None);
        let cards = ui.theme().is_some_and(|t| t.cards);
        let data = Data::new(facts, d.pads, d.snapshot.as_ref(), &pics, cards);
        let mut p = Preview {
            window,
            ui,
            menu,
            data,
            pics,
            snap: d.snapshot,
            family: d.family,
            canvas: Vec::new(),
            size: (0, 0),
            current: 0,
            web: None,
            strip: None,
            captures: CapturesWriter::default(),
            cards: Default::default(),
            told: Book::default(),
            chat: None,
            view: View::default(),
            picture: None,
        };
        p.resize(w, h);
        p.machine(&Machine {
            battery_pct: -1,
            charging: false,
            net_kind: "wifi",
            net_level: 3,
        });
        p.ui.show().map_err(|e| e.to_string())?;
        p.ui.prerender_words();
        // open, as the loop does it: false, a tick, then true
        p.reopen();
        Ok(p)
    }

    /// A new size: new canvas, the globals seeded again, the guide at its first tab.
    pub fn resize(&mut self, w: u32, h: u32) {
        self.size = (w, h);
        self.canvas = vec![Bgra::default(); w as usize * h as usize];
        self.window.set_size(slint::PhysicalSize::new(w, h));
        self.window.request_redraw();
        let pics = Pictures::of(self.ui.theme(), (w, h), None);
        if pics.sizes != self.pics.sizes {
            // the games' pictures once more, as large as they are drawn now
            let (facts, pads) = (self.data.running.clone(), self.data.pads);
            self.data = Data::new(facts, pads, self.snap.as_ref(), &pics, self.data.cards);
            self.pics = pics;
            // so are the cards', at the next [`Preview::cards`]
            self.cards = Default::default();
        }
        self.ui.seed_guide(
            w as f32,
            h as f32,
            &self.data,
            "12:53 AM",
            "Monday, December 7",
            &self.family,
        );
        self.seed_share();
        crate::foot::draw(&self.ui.ui, &self.data, &self.pics);
        self.ui.prerender_words();
        self.menu.page = Page::Main;
        self.ui.set_str("page", "main");
    }

    /// What the user has set in the theme, as the console's file says it (`guide_params`).
    pub fn params(&mut self, set: lco_core::guide_params::Params) {
        self.data.params.values = set;
        crate::globals::seed_params(&self.ui.ui, &self.data.params);
    }

    /// The text size the user has chosen (1.0 as it was designed).
    pub fn text_size(&mut self, size: f64) {
        self.data.params.font_scale = size;
        crate::globals::seed_params(&self.ui.ui, &self.data.params);
    }

    /// The keys of the two made-up pads of [`Preview::page`].
    pub fn pad_keys(&self) -> [&'static str; 2] {
        if self.family == "playstation" {
            ["054c:0ce6@x", "045e:028e@y"]
        } else {
            ["045e:028e@x", "045e:028e@y"]
        }
    }

    /// The computer's battery and network. They are made up, so that pictures are the same on every one.
    pub fn machine(&mut self, m: &Machine) {
        crate::globals::set_machine(&self.ui.ui, m);
    }

    /// The controllers that are there with their batteries: the first is the one in use.
    pub fn batteries(&mut self, seen: &[lco_desktop::pad_battery::PadSeen]) {
        self.menu.set_batteries(seen);
        crate::globals::set_pad(
            &self.ui.ui,
            lco_desktop::pad_battery::pad_in_use(seen, None),
        );
    }

    /// The Share tab's rows from the snapshot's facts, as the overlay puts them before it shows.
    fn seed_share(&self) {
        self.share_drop(false);
    }

    /// The Share tab's rows with the menu of "Save gameplay" open (its lengths) or closed (1.34, a small menu since 1.39).
    pub fn share_drop(&self, open: bool) {
        let menu = crate::share::Share::new(self.snap.as_ref())
            .map_or_else(Default::default, |s| s.menu(self.ui.draws_captures()));
        crate::globals::set_share(&self.ui.ui, &menu, open);
    }

    /// The volume and the brightness the guide shows (1.35), with the menu of their row open or closed (1.39).
    pub fn levels(&self, state: lco_core::hot::State, open: bool) {
        let ui = &self.ui.ui;
        crate::globals::set_hot(ui, state);
        crate::globals::menu_close(ui);
        if open {
            crate::globals::menu_press(ui, lco_core::hot::LEVELS);
        }
        self.foot();
    }

    /// The card at the foot (1.53) for what the guide knows now, as the overlay's loop writes it.
    fn foot(&self) {
        crate::foot::draw(&self.ui.ui, &self.data, &self.pics);
    }

    /// A on what opens a small menu of the guide ("power.menu", "hot.card", 1.53): it opens, or closes again.
    pub fn small_menu(&self, id: &str) -> bool {
        crate::globals::menu_press(&self.ui.ui, id)
    }

    /// The guide with another word of the theme on its rows than its own theme.toml has (1.53): `said` is a theme.toml.
    pub fn wishes(&self, said: &str) {
        let toml = toml::from_str(said).expect("a theme.toml");
        let wishes = lco_core::guide_menu::Wishes::of_theme(&toml);
        crate::globals::set_menus(true, &wishes);
        crate::globals::refresh_guide_menu(&self.ui.ui);
        self.foot();
    }

    /// New values, as a step or a read of the overlay's loop writes them; an open menu stays open.
    pub fn hot_values(&self, state: lco_core::hot::State) {
        crate::globals::set_hot(&self.ui.ui, state);
        self.foot();
    }

    /// `GuideMenu.cards` (1.49): these from now on, as the overlay writes them (what did not change is left alone). The game
    /// that runs has the picture of the snapshot, the others the file they name.
    pub fn cards(&mut self, cards: Vec<lco_core::guide_cards::Card>) {
        let running = self.data.running_file.clone();
        let s = self.pics.sizes;
        self.cards.show(&self.ui.ui, cards, |_, c| {
            let own = running
                .as_ref()
                .filter(|_| c.kind == lco_core::guide_cards::PLAYING);
            let Some(p) = c.picture.as_ref().or(own) else {
                return (None, None);
            };
            let wide = s.wide.filter(|_| c.has_wide()).and_then(|w| {
                crate::globals::drawn(c.wide.as_ref().unwrap_or(p), Shape::of(Some(w)))
            });
            (crate::globals::drawn(p, Shape::of(s.card)), wide)
        });
    }

    /// `Toasts.history`, `unseen` and `quiet` (1.49): this from now on, as the overlay writes it.
    pub fn told(&mut self, b: Book) {
        self.told = b;
        self.write_told();
    }

    fn write_told(&self) {
        let now = captures::clock()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        let sizes = self.pics.sizes;
        let rows = self.told.list.iter().map(|t| {
            let picture = t.picture.as_deref().zip(sizes.notice);
            let picture = picture.and_then(|(p, size)| crate::globals::drawn(p, sizes.game(size)));
            crate::globals::told_value(t, &notices::when_text(t.at, now), picture)
        });
        let (unseen, quiet) = (self.told.unseen, self.told.quiet);
        crate::globals::set_told(&self.ui.ui, rows.collect(), unseen, quiet);
    }

    /// What the guide did with the list since the last call takes effect, as it does in the overlay's loop.
    pub fn follow_told(&mut self) {
        let asked = self.ui.take_asked();
        if asked.is_empty() {
            return;
        }
        for a in &asked {
            self.told.answer(a);
        }
        self.write_told();
    }

    /// A notice pops up, or goes.
    pub fn notice(&self, n: Option<&lco_core::guide::Notice>) {
        self.ui.set_notice(n, &self.pics);
    }

    /// The friends on Steam over the guide (1.60), opened on `what` ("", "messages", "chat:<id>") as the overlay's loop does it. The
    /// files of the add-on, and the pictures in `faces/`, are those in `dir`. False: this theme has no place for them here.
    pub fn friends(&mut self, dir: &Path, what: &str) -> bool {
        if !self.ui.draws_friends() {
            return false;
        }
        // (one that goes takes its file with it)
        self.chat = None;
        let mut c = crate::friends::Chat::at(dir, dir.join("faces"));
        c.drawn_as(&self.pics.sizes);
        c.open(what, false);
        self.chat = Some(c);
        self.friends_written();
        true
    }

    /// A key while they are up; what the loop would have to do then, in a word ("nothing", "closed", "back", "write", "console", "join", "join here").
    pub fn friends_key(&mut self, key: &str) -> &'static str {
        use crate::friends::Out;
        let Some(c) = &mut self.chat else {
            return "nothing";
        };
        let out = match c.key(key) {
            Out::Nothing => "nothing",
            Out::Closed => "closed",
            Out::Back => "back",
            Out::Write { .. } => "write",
            Out::Console => "console",
            Out::Join { here: true, .. } => "join here",
            Out::Join { .. } => "join",
        };
        self.friends_written();
        out
    }

    /// The add-on wrote something: they look at it now.
    pub fn friends_look(&mut self) {
        if let Some(c) = &mut self.chat {
            c.tick(Instant::now(), true);
        }
        self.friends_written();
    }

    /// The user sends this to that friend.
    pub fn friends_send(&mut self, who: &str, text: &str) {
        if let Some(c) = &mut self.chat {
            c.send(who, text);
        }
        self.friends_written();
    }

    /// What the theme told them since the last call is heard (the pointer, how far a chat can be turned), as in the overlay's loop.
    pub fn friends_hear(&mut self) {
        for e in self.ui.take_events() {
            if let (crate::globals::Ev::Friends(a), Some(c)) = (e, &mut self.chat) {
                c.asked(&a);
            }
        }
        self.friends_written();
    }

    fn friends_written(&mut self) {
        let Some(c) = &mut self.chat else {
            return;
        };
        self.ui
            .set_sub(if c.on() { crate::friends::SUB } else { "" });
        self.ui
            .set_str("heading", &lco_core::ui_words::tr("Friends"));
        if c.write(&self.ui) {
            crate::globals::set_hints(&self.ui.ui, &c.hints());
        }
        if !c.on() {
            self.follow_hints();
        }
    }

    /// Whether the theme asks for cards, and whether the host darkens the game behind it (`[overlay]` of theme.toml, 1.49).
    pub fn wants(&self) -> (bool, bool) {
        self.ui.theme().map_or((false, true), |t| (t.cards, t.dim))
    }

    /// The prompts follow the bar, as the overlay's loop does it after every press. (A page of the host's own has its own.)
    pub fn follow_hints(&self) {
        if self.menu.page == Page::Main {
            crate::globals::set_hints(&self.ui.ui, &self.row_hints());
        }
    }

    /// The prompts the overlay puts under the guide for the row the bar is on, as (glyph, label).
    pub fn row_hints(&self) -> Vec<(String, String)> {
        crate::globals::row_hints(&self.cursor().1)
    }

    /// A strip of `n` captures with the bar on `cursor`, nothing grown. The cards are made up: clips and, every third
    /// one from the second, screenshots; their thumbnails are 16:9, 21:9 and 4:3 in turn. No file, no player.
    pub fn captures_strip(&mut self, n: usize, cursor: usize) {
        self.picture = None;
        self.view = View {
            items: (0..n)
                .map(|i| made_up_item(i, self.pics.sizes.capture))
                .collect(),
            cursor: cursor.min(n.saturating_sub(1)),
            empty_text: captures::empty_text(n, true),
            ..View::default()
        };
        self.write_captures();
    }

    /// The card at `cursor` of a strip of `n`, grown. `state` is `Captures.preview-state` ("poster", "playing",
    /// "paused", "ended", "failed"), `progress` how far a clip is (a screenshot has none), `note` the host's words
    /// (with "failed"). A generated picture stands for the frame; a clip on its "poster" or "failed" has none, so the
    /// thumbnail stands in.
    pub fn captures_grown(
        &mut self,
        n: usize,
        cursor: usize,
        state: &'static str,
        progress: f32,
        note: &str,
    ) {
        self.captures_strip(n, cursor);
        let Some(card) = self.view.items.get(self.view.cursor) else {
            return;
        };
        let clip = card.kind == "clip";
        let (id, game) = (card.id.clone(), card.title.clone());
        let kind = if clip {
            captures::Kind::Clip
        } else {
            captures::Kind::Shot
        };
        let frame = !clip || matches!(state, "playing" | "paused" | "ended");
        self.picture = frame.then(|| {
            let (tw, th) = card.thumb.as_ref().map_or((16, 9), |p| (p.w, p.h));
            let (w, h) = share_tab::pip_size(self.size.1);
            let w = w.min(h * tw / th);
            Arc::new(made_up_picture(w, w * th / tw, self.view.cursor + 3))
        });
        self.view.preview_id = id;
        self.view.preview_state = state;
        self.view.preview_note = note.to_string();
        self.view.preview_has_image = self.picture.is_some();
        self.view.preview_hints = captures::hints(kind, state)
            .into_iter()
            .map(|(g, l)| (g, lco_core::ui_words::tr(l)))
            .collect();
        self.view.menu_title = game;
        if clip && state != "failed" {
            // (before its first picture there is nothing to step in)
            self.view.preview_at_start = progress <= 0.0 || state == "poster";
            self.view.preview_at_end = progress >= 1.0 || state == "poster";
            self.view.preview_progress = progress;
            self.view.preview_time_text = made_up_time(progress);
        }
        self.write_captures();
    }

    /// The Start menu over the grown preview, open or closed.
    pub fn captures_menu(&mut self, open: bool) {
        self.view.menu_open = open;
        self.view.menu = if open {
            share_tab::MENU.to_vec()
        } else {
            Vec::new()
        };
        let kind = match self.view.items.get(self.view.cursor) {
            Some(i) if i.kind == "clip" => captures::Kind::Clip,
            _ => captures::Kind::Shot,
        };
        self.view.preview_hints = if open {
            captures::menu_hints()
        } else {
            captures::hints(kind, self.view.preview_state)
        }
        .into_iter()
        .map(|(g, l)| (g, lco_core::ui_words::tr(l)))
        .collect();
        self.write_captures();
    }

    /// The grown clip while it is trimmed (1.46): `state` is `Captures.trim-state`, the part goes `from`..`to` and the clip
    /// is `at`. The times are those of a clip of 61.6 s, the filmstrip is made up, the legend is the longest of the state.
    pub fn captures_trim(&mut self, state: &'static str, from: f32, to: f32, at: f32) {
        let time = |part: f32| format!("0:{:05.2}", part * 61.6);
        let (start, end) = (format!("Start {}", time(from)), format!("End {}", time(to)));
        let v = &mut self.view;
        v.preview_progress = at;
        (v.preview_at_start, v.preview_at_end) = (at <= from, at >= 1.0);
        let (left, title, right) = match state {
            "start" => (time(at), "Find the start".to_string(), "1:01.60".into()),
            "end" => (start, "Find the end".to_string(), time(at)),
            "save" => (start, format!("{} kept", time(to - from)), end),
            _ => (start, "Saving\u{2026}".to_string(), end),
        };
        v.trim = share_tab::trim::TrimView {
            state,
            from,
            to,
            strip: v.trim.strip.take().or_else(|| {
                let (w, h) = (lco_core::trim::STRIP.1, lco_core::trim::STRIP.2);
                let n = lco_core::trim::STRIP.0;
                let mut rgba = vec![0; (w * n * h * 4) as usize];
                for i in 0..n {
                    let one = made_up_picture(w, h, i as usize);
                    for y in 0..h as usize {
                        let (row, all) = (w as usize * 4, (w * n) as usize * 4);
                        let x = y * all + i as usize * row;
                        rgba[x..x + row].copy_from_slice(&one.rgba[y * row..(y + 1) * row]);
                    }
                }
                Some(Arc::new(share_tab::Pixels { w: w * n, h, rgba }))
            }),
            start_text: left,
            title,
            end_text: right,
        };
        v.menu_open = state == "save";
        v.menu_title = "Save trimmed clip".into();
        v.menu = if state == "save" {
            share_tab::trim::SAVE_MENU.to_vec()
        } else {
            Vec::new()
        };
        let hints: &[(&str, &str)] = match state {
            "start" => &[
                ("a", "Start here"),
                ("dpad-h", "1 s"),
                ("lb+rb", "1 picture"),
                ("y", "Play"),
                ("b", "Back"),
            ],
            "end" => &[
                ("a", "End here"),
                ("dpad-h", "1 s"),
                ("lb+rb", "1 picture"),
                ("x", "To the end"),
                ("y", "Play from the start"),
                ("b", "Back"),
            ],
            "save" => &[("a", "Select"), ("b", "Change the end")],
            _ => &[("b", "Back")],
        };
        v.preview_hints = hints.iter().map(|(g, l)| (*g, l.to_string())).collect();
        self.write_captures();
    }

    /// No captures at all: the words of the empty strip.
    pub fn captures_empty(&mut self) {
        self.captures_strip(0, 0);
    }

    /// The playing clip moved on: only the picture, the bar and the time are written, as for a new frame.
    pub fn captures_moved(&mut self, progress: f32) {
        self.view.preview_progress = progress;
        self.view.preview_at_start = progress <= 0.0;
        self.view.preview_at_end = progress >= 1.0;
        self.view.preview_time_text = made_up_time(progress);
        let picture = self.picture.as_ref().map(|p| (&p.rgba[..], (p.w, p.h)));
        self.captures.moved(&self.ui.ui, &self.view, picture);
    }

    fn write_captures(&mut self) {
        let picture = self.picture.as_ref().map(|p| (&p.rgba[..], (p.w, p.h)));
        self.captures.write(&self.ui.ui, &self.view, picture);
    }

    /// Call a callback of a global as the theme would, for tests of what reaches the host; false when the theme has no
    /// such callback.
    pub fn theme_says(
        &self,
        global: &str,
        callback: &str,
        args: &[slint_interpreter::Value],
    ) -> bool {
        self.ui.ui.invoke_global(global, callback, args).is_ok()
    }

    /// Take the confirm away.
    pub fn ui_ask_off(&self) {
        self.ui.ask(None);
        crate::globals::set_hints(&self.ui.ui, &crate::globals::top_hints());
    }

    /// New games and facts (seeded at the next [`Preview::resize`]).
    pub fn set_data(&mut self, d: PreviewData) {
        let facts = d.running();
        let (snap, cards) = (d.snapshot.as_ref(), self.data.cards);
        self.data = Data::new(facts, d.pads, snap, &self.pics, cards);
        self.snap = d.snapshot;
        self.family = d.family;
    }

    /// The Controllers and Controller layout rows for what InputPlumber answered, put into the open
    /// guide as the overlay does when the worker's state arrives.
    pub fn set_controllers(&mut self, c: lco_core::guide::ControllerFact) {
        self.data.set_controllers(self.snap.as_ref(), c);
        crate::globals::seed_rows(&self.ui.ui, &self.data);
    }

    /// New rows and games while the guide is open: the globals are set again, the guide is not
    /// entered again (what the console does when a game starts, or the library changes).
    pub fn reload(&mut self, d: PreviewData) {
        self.set_data(d);
        crate::globals::seed_data(&self.ui.ui, &self.data, "21:04", "Monday, December 7");
        self.foot();
    }

    /// `Actions.main` replaced by these `(id, label)` rows.
    pub fn set_main(&self, rows: &[(&str, &str)]) {
        crate::globals::set_main(&self.ui.ui, rows);
    }

    /// `Lco.overlay` set to `on` (a test of the console's flavour of the guide: with Quick launch).
    pub fn set_overlay(&self, on: bool) {
        let _ =
            self.ui
                .ui
                .set_global_property("Lco", "overlay", slint_interpreter::Value::Bool(on));
        crate::globals::refresh_guide_menu(&self.ui.ui);
    }

    /// `Actions.power` replaced by these `(id, label, quit)` rows.
    pub fn set_power(&self, rows: &[(&str, &str, bool)]) {
        crate::globals::set_power(&self.ui.ui, rows);
    }

    /// The value of `Global.property` in the guide's component (what the host seeded), for tests.
    pub fn global_value(&self, global: &str, property: &str) -> Option<slint_interpreter::Value> {
        self.ui.ui.get_global_property(global, property).ok()
    }

    /// Calls a callback of the theme's globals, as a press in the guide does.
    pub fn invoke(&self, global: &str, callback: &str, args: &[slint_interpreter::Value]) {
        let _ = self.ui.ui.invoke_global(global, callback, args);
    }

    /// The tab in front and the id of the row the bar is on (a game's key on the first two tabs);
    /// during a tab turn the row of the tab it turns to.
    pub fn cursor(&self) -> (i32, String) {
        let tab = match self.ui.ui.get_property("tab") {
            Ok(slint_interpreter::Value::Number(n)) => n as i32,
            _ => -1,
        };
        let id = match self.ui.ui.get_property("cur-id") {
            Ok(slint_interpreter::Value::String(s)) => s.to_string(),
            _ => String::new(),
        };
        (tab, id)
    }

    /// The guide's window, for a test that writes its globals the way the overlay's loop does.
    #[doc(hidden)]
    pub fn component(&self) -> &slint_interpreter::ComponentInstance {
        &self.ui.ui
    }

    /// The sounds the guide asks for from now on, by name.
    pub fn hear(&self) -> Rc<std::cell::RefCell<Vec<String>>> {
        let heard: Rc<std::cell::RefCell<Vec<String>>> = Rc::default();
        let to = heard.clone();
        let _ = self.ui.ui.set_global_callback("Lco", "sound", move |a| {
            if let Some(slint_interpreter::Value::String(s)) = a.first() {
                to.borrow_mut().push(s.to_string());
            }
            slint_interpreter::Value::Void
        });
        heard
    }

    /// Count the sounds the guide asks for from now on.
    pub fn count_sounds(&self) -> Rc<std::cell::Cell<usize>> {
        let n = Rc::new(std::cell::Cell::new(0));
        let m = n.clone();
        let _ = self.ui.ui.set_global_callback("Lco", "sound", move |_| {
            m.set(m.get() + 1);
            slint_interpreter::Value::Void
        });
        n
    }

    /// What the guide asked for since the last call, as text (`OpenGame("7")`, `Go("home")`).
    pub fn take_events(&self) -> Vec<String> {
        self.ui
            .take_events()
            .iter()
            .map(|e| format!("{e:?}"))
            .collect()
    }

    pub fn key(&self, k: &str) {
        self.ui.key(k, false);
    }

    /// A button of a pad by its code in the kernel, under the name the overlay's loop has for it.
    pub fn button(&self, code: u16) {
        if let Some(a) = crate::pad::key_act(code, false, &[]) {
            self.ui.key(crate::key_name(a), false);
        }
    }

    pub fn open_on(&self, tab: i32, row: i32) {
        self.ui.call(
            "open-on",
            &[
                slint_interpreter::Value::Number(tab as f64),
                slint_interpreter::Value::Number(row as f64),
            ],
        );
    }

    /// The confirm of a quit, as the loop opens it: the game that runs, by its name and, when the
    /// snapshot has it on a shelf, its picture.
    pub fn quit_confirm(&self) {
        let kind = self
            .data
            .running
            .as_ref()
            .map_or(lco_core::guide::SUBJECT_GAME, |r| r.kind());
        let (title, body, buttons) = lco_core::guide::stop_confirm(kind);
        let name = self.data.running.as_ref().map_or("", |r| r.name.as_str());
        self.ui.ask(Some(Ask {
            title,
            body,
            buttons,
            subject: Some(AskGame {
                name,
                picture: self.data.running_art.clone(),
                kind,
            }),
        }));
        crate::globals::set_hints(
            &self.ui.ui,
            &[("a".into(), "Select".into()), ("b".into(), "Cancel".into())],
        );
    }

    /// The confirm of a power action: the text only.
    pub fn power_confirm(&self, action: lco_core::guide::PowerAction) {
        if let Some((title, body, buttons)) = lco_core::guide::power_confirm(action) {
            self.ui.ask(Some(Ask {
                title,
                body,
                buttons,
                subject: None,
            }));
            crate::globals::set_hints(
                &self.ui.ui,
                &[("a".into(), "Select".into()), ("b".into(), "Cancel".into())],
            );
        }
    }

    /// The button with the bar, as the pad moves it.
    pub fn ask_select(&self, i: i32) {
        self.ui.set_int("ask-sel", i);
    }

    /// The confirm answered (`chosen`: a button) and taken away.
    pub fn ask_close(&self, chosen: bool) {
        self.ui.ask_close(chosen);
    }

    /// What the pointer did in the confirm since the last call (see `Style::take_asks`).
    pub fn take_asks(&self) -> Vec<i32> {
        self.ui.take_asks()
    }

    /// Where the parts of the confirm stand, in pixels of the window, as the panel has laid them out.
    pub fn ask_geometry(&self) -> AskGeometry {
        let n = |k: &str| match self.ui.ui.get_property(k) {
            Ok(slint_interpreter::Value::Number(v)) => v as f32,
            _ => f32::NAN,
        };
        AskGeometry {
            name_top: n("ask-name-top"),
            name_bottom: n("ask-name-bottom"),
            warn_top: n("ask-warn-top"),
            warn_bottom: n("ask-warn-bottom"),
            rows_top: n("ask-rows-top"),
            picture_top: n("ask-picture-top"),
            picture_bottom: n("ask-picture-bottom"),
            slab_top: n("ask-slab-top"),
            slab_bottom: n("ask-slab-bottom"),
            name_lines: n("ask-name-lines") as i32,
            warn_lines: n("ask-warn-lines") as i32,
        }
    }

    /// A click of the mouse at this place of the window (the pointer moves there first).
    pub fn click(&self, x: f32, y: f32) {
        use slint::platform::{PointerEventButton, WindowEvent};
        let position = slint::LogicalPosition::new(x, y);
        let w = &self.window;
        w.dispatch_event(WindowEvent::PointerMoved { position });
        w.dispatch_event(WindowEvent::PointerPressed {
            position,
            button: PointerEventButton::Left,
        });
        w.dispatch_event(WindowEvent::PointerReleased {
            position,
            button: PointerEventButton::Left,
        });
    }

    /// The mouse moves to this place of the window.
    pub fn hover(&self, x: f32, y: f32) {
        use slint::platform::WindowEvent;
        let position = slint::LogicalPosition::new(x, y);
        self.window
            .dispatch_event(WindowEvent::PointerMoved { position });
    }

    /// One of the overlay's own pages (the Controllers page with two pads, the profile pages).
    pub fn page(&mut self, page: OwnPage) {
        let keys = self.pad_keys();
        self.page_of(page, &[(keys[0], "Pad 1", true), (keys[1], "Pad 2", false)]);
    }

    /// The bar on row `i` of that page, as Up and Down put it there; the prompts follow.
    pub fn page_row(&mut self, i: usize) {
        self.current = i.min(self.menu.items.len().saturating_sub(1));
        crate::focus(&self.ui, &self.menu, self.current, menu::CELL_ROW);
    }

    /// The same with these controllers: key, name, and whether games see it. Every second one is wireless.
    pub fn page_of(&mut self, page: OwnPage, pads: &[(&str, &str, bool)]) {
        let page = match page {
            OwnPage::Controllers => Page::Controllers,
            OwnPage::Profiles => Page::Profiles(0),
            OwnPage::Template => Page::Template(0),
        };
        use lco_desktop::inputplumber::{Pad, State};
        self.menu.state = Some(State {
            managing: true,
            pads: pads
                .iter()
                .enumerate()
                .map(|(i, (key, name, on))| Pad {
                    path: format!("/p/{}", i + 1),
                    name: (*name).to_owned(),
                    key: (*key).to_owned(),
                    on: *on,
                    wireless: i % 2 == 1,
                    rumble: true,
                    ..Pad::default()
                })
                .collect(),
        });
        self.menu.set_layouts(
            Some(("g".into(), "Game".into())),
            vec![lco_core::pad_combo::PadButton::Guide],
            lco_desktop::layout::Layouts::default(),
        );
        let id = self.menu.go(page, "");
        self.current = self.menu.rebuild(id.as_deref(), 0);
        crate::show(&self.ui, &self.menu, &self.menu.status());
        crate::focus(&self.ui, &self.menu, self.current, menu::CELL_ROW);
        self.ui.set_str("glyphs", &self.family.clone());
    }

    /// The Controllers page as [`Preview::page_of`] opens it, with the focus on the switch of a game that only knows
    /// Xbox controllers; with `is_pressed` it was turned on just now.
    pub fn xbox_switch(&mut self, pads: &[(&str, &str, bool)], is_pressed: bool) {
        self.page_of(OwnPage::Controllers, pads);
        self.menu.changes_types = true;
        let switch = Some(lco_desktop::profile_rows::AS_XBOX);
        self.current = self.menu.rebuild(switch, 0);
        let mut status = self.menu.status();
        let press = self.menu.press(Act::Accept, self.current, menu::CELL_ROW);
        if let (true, menu::Do::Op(op, _, said)) = (is_pressed, press) {
            (_, status) = self.menu.run(op, &said);
            self.current = self.menu.rebuild(switch, 0);
        }
        crate::show(&self.ui, &self.menu, &status);
        crate::focus(&self.ui, &self.menu, self.current, menu::CELL_ROW);
    }

    /// The line the loop shows after a key it refused or acted on ("One controller has to stay
    /// on"), on the page that is open.
    pub fn say(&mut self, status: &str) {
        crate::show(&self.ui, &self.menu, status);
    }

    /// The Controllers page as it comes when the first read of InputPlumber failed (`fail`) or
    /// has not answered yet.
    pub fn controllers_page_without_state(&mut self, fail: bool) {
        self.menu = Menu::new(false);
        if fail {
            self.menu.take(&Err("no bus".into()));
        }
        let id = self.menu.go(Page::Controllers, "");
        self.current = self.menu.rebuild(id.as_deref(), 0);
        crate::show(&self.ui, &self.menu, &self.menu.status());
        crate::focus(&self.ui, &self.menu, self.current, menu::CELL_ROW);
        self.ui.set_str("glyphs", &self.family.clone());
    }

    /// The web browser's bar, as Y over the browser opens it: the browser's state read from `state` (a
    /// file as [`lco_core::browser::bar::write_state`] writes it; none there: the browser does not answer).
    /// The theme sees the bar open anew each time (in the overlay it opens once, as the process starts).
    pub fn web_bar(&mut self, state: &Path) {
        self.open_web(state, false);
    }

    /// The keyboard of a field the player clicked on the page (each key goes into the page),
    /// the field as `state` describes it (its `field`).
    pub fn web_page_keys(&mut self, state: &Path) {
        self.open_web(state, true);
    }

    fn open_web(&mut self, state: &Path, keys: bool) {
        if self.web.take().is_some() {
            let _ = self.ui.ui.set_global_property(
                "Browser",
                "open",
                slint_interpreter::Value::Bool(false),
            );
            slint::platform::update_timers_and_animations();
        }
        self.web = Some(crate::web::Bar::open(&self.ui, state.to_path_buf(), keys));
        self.reopen();
        slint::platform::update_timers_and_animations();
        // the theme put its cursor back on the address: the hints follow it, as the overlay's loop does
        if let Some(w) = self.web.as_mut() {
            w.tick(&self.ui);
        }
    }

    /// The web browser's tab strip (API 1.20), as the waiting overlay draws it while the console
    /// wants it: the bar closed, the tabs read from `state`, shown and held as `strip` says.
    pub fn web_strip(&mut self, state: &Path, strip: lco_core::guide::Strip) {
        if self.web.take().is_some() {
            let _ = self.ui.ui.set_global_property(
                "Browser",
                "open",
                slint_interpreter::Value::Bool(false),
            );
        }
        let v = self
            .strip
            .get_or_insert_with(|| crate::web::StripView::at(state.to_path_buf()));
        v.set(&self.ui, strip);
        slint::platform::update_timers_and_animations();
    }

    /// A press of the pad on the web browser's bar ("up" "down" "left" "right" "accept" "back" "x" "y" "lb" "rb"
    /// "lt" "rt" "ls" "rs" "start" "view").
    /// Some: the overlay closes with this code.
    pub fn web_press(&mut self, k: &str) -> Option<i32> {
        use crate::pad::Act;
        let act = match k {
            "up" => Act::Up,
            "down" => Act::Down,
            "left" => Act::Left,
            "right" => Act::Right,
            "accept" => Act::Accept,
            "back" => Act::Back,
            "x" => Act::X,
            "y" => Act::Y,
            "lb" => Act::Lb,
            "rb" => Act::Rb,
            "lt" => Act::Lt,
            "rt" => Act::Rt,
            "ls" => Act::Ls,
            "rs" => Act::Rs,
            "start" => Act::Start,
            "view" => Act::Select,
            _ => return None,
        };
        // what the theme does on a change (its cursor follows the tab in front) is done before the press,
        // as the overlay's loop does between two presses
        slint::platform::update_timers_and_animations();
        let w = self.web.as_mut()?;
        let code = w.act(&self.ui, act, false);
        let code = code.or_else(|| w.events(&self.ui));
        slint::platform::update_timers_and_animations();
        code
    }

    /// What the web browser's bar has typed so far (its keyboard is up).
    pub fn web_typed(&self) -> Option<String> {
        self.web.as_ref()?.model.entry.as_ref().map(|e| e.text())
    }

    /// The commands the web browser's bar sent since the last call, oldest first.
    pub fn web_sent(&mut self) -> Vec<lco_core::browser::link::Cmd> {
        self.web
            .as_mut()
            .map_or_else(Vec::new, |w| w.sent.drain(..).collect())
    }

    /// Draw what changed since the last call.
    pub fn render(&mut self) -> Option<Drawn> {
        slint::platform::update_timers_and_animations();
        let w = self.size.0 as usize;
        let mut out = None;
        let canvas = &mut self.canvas;
        let t = Instant::now();
        self.window.draw_if_needed(|r| {
            let region = r.render(canvas, w);
            let rects = surface::region_rects(&region);
            let pixels = rects.iter().map(|r: &Rect| r.w as u64 * r.h as u64).sum();
            out = Some(Drawn {
                time: t.elapsed(),
                rects: rects.iter().map(|r| (r.x, r.y, r.w, r.h)).collect(),
                pixels,
            });
        });
        out
    }

    /// Frames until nothing is left to draw and nothing moves: what the guide does after a key (it moves as the
    /// user's motion setting says) is played out in real time, a frame every 16 ms like the compositor's callbacks.
    /// Returns how many frames were drawn.
    pub fn settle(&mut self) -> usize {
        self.play().len()
    }

    /// Like [`Preview::settle`], but gives the time each frame took to draw.
    pub fn play(&mut self) -> Vec<Drawn> {
        let mut frames = Vec::new();
        let start = Instant::now();
        // an animation that never ends would be a bug: stop after 5 s
        while start.elapsed() < Duration::from_secs(5) {
            let drawn = self.render();
            let was = drawn.is_some();
            frames.extend(drawn);
            if !was && !self.window.has_active_animations() {
                break;
            }
            std::thread::sleep(Duration::from_millis(16));
        }
        frames
    }

    /// Whether anything moves (the guide's timelines and animations).
    pub fn animating(&self) -> bool {
        self.window.has_active_animations()
    }

    /// The guide closed (`open` false) and played out: the frames it drew while it shrank.
    pub fn close(&mut self) -> Vec<Drawn> {
        self.ui.set("open", slint_interpreter::Value::Bool(false));
        self.play()
    }

    /// The guide told to close, nothing drawn yet (`close` plays it out).
    pub fn shut(&mut self) {
        self.ui.set("open", slint_interpreter::Value::Bool(false));
    }

    /// The alpha of one pixel of the last frame (0: the game behind shows as it is).
    pub fn alpha_at(&self, x: u32, y: u32) -> u8 {
        let i = y as usize * self.size.0 as usize + x as usize;
        self.canvas.get(i).map_or(0, |p| p.a)
    }

    /// The guide open again, as the overlay does on a show: false, one tick, then true.
    pub fn reopen(&mut self) {
        self.ui.set("open", slint_interpreter::Value::Bool(false));
        slint::platform::update_timers_and_animations();
        self.ui.set("open", slint_interpreter::Value::Bool(true));
    }

    /// Fraction of pixels that are fully transparent.
    pub fn transparent(&self) -> f64 {
        self.canvas.iter().filter(|p| p.a == 0).count() as f64 / self.canvas.len().max(1) as f64
    }

    /// Save the picture as it is, with its alpha (straight, not premultiplied), for comparing with another render.
    pub fn save_rgba(&self, path: &Path) -> Result<(), String> {
        let (w, h) = self.size;
        let mut img = image::RgbaImage::new(w, h);
        for (i, p) in self.canvas.iter().enumerate() {
            let un = |c: u8| {
                if p.a == 0 {
                    0
                } else {
                    (c as u32 * 255 / p.a as u32).min(255) as u8
                }
            };
            img.put_pixel(
                (i as u32) % w,
                (i as u32) / w,
                image::Rgba([un(p.r), un(p.g), un(p.b), p.a]),
            );
        }
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        img.save(path).map_err(|e| e.to_string())
    }

    /// Save the picture over a dark blue-grey, as it looks over a game, and a corner of the
    /// canvas at full alpha shows the transparent parts.
    pub fn save_png(&self, path: &Path) -> Result<(), String> {
        let (w, h) = self.size;
        let mut img = image::RgbaImage::new(w, h);
        for (i, p) in self.canvas.iter().enumerate() {
            let (x, y) = ((i as u32) % w, (i as u32) / w);
            // the "game": a gradient with a pattern, so transparency is visible
            let g = (40 + (y * 60 / h)) as u32
                + if ((x / 64) + (y / 64)) % 2 == 0 {
                    12
                } else {
                    0
                };
            let k = 255 - p.a as u32;
            let mix = |c: u8, bg: u32| (c as u32 + bg * k / 255).min(255) as u8;
            img.put_pixel(
                x,
                y,
                image::Rgba([mix(p.r, g), mix(p.g, g + 14), mix(p.b, g + 30), 255]),
            );
        }
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        img.save(path).map_err(|e| e.to_string())
    }
}

/// One page of the layout menu as the menu itself builds it, for the render tests.
#[doc(hidden)]
pub struct PreviewPage {
    pub name: &'static str,
    pub heading: String,
    pub status: String,
    pub hint: String,
    /// The note under the legend, and the legend of the row `cur` (see `Menu::legend`).
    pub note: &'static str,
    pub cur: usize,
    pub legend: Vec<(&'static str, String)>,
    pub family: &'static str,
    /// (id, label, detail, off)
    pub rows: Vec<(String, String, String, bool)>,
}

/// The profile pages of a game with a pad of `family` ("xbox" or "playstation") as Player 1: the
/// profiles of the slot, and what a new one starts from.
#[doc(hidden)]
pub fn preview_profile_pages(family: &str) -> Vec<PreviewPage> {
    use lco_desktop::inputplumber::{Pad, State};
    let key = if family == "playstation" {
        "054c:0ce6@x"
    } else {
        "045e:028e@x"
    };
    let pad = |n: u8, key: &str| Pad {
        path: format!("/p/{n}"),
        name: format!("Pad {n}"),
        key: key.to_string(),
        on: true,
        wireless: false,
        rumble: true,
        ..Pad::default()
    };
    let mut m = Menu::new(true);
    m.state = Some(State {
        managing: true,
        pads: vec![pad(1, key), pad(2, "045e:028e@y")],
    });
    m.set_layouts(
        Some(("g".into(), "Game".into())),
        vec![lco_core::pad_combo::PadButton::Guide],
        lco_desktop::layout::Layouts::default(),
    );
    let mut out = Vec::new();
    let mut snap = |m: &mut Menu| {
        m.rebuild(None, 0);
        let cur = 0;
        out.push(PreviewPage {
            note: m.note(),
            cur,
            legend: m.legend(cur),
            name: m.page_name(),
            heading: m.heading(),
            status: m.status(),
            hint: m.hint_at(cur),
            family: menu::family(key),
            rows: m
                .items
                .iter()
                .map(|i| (i.id.clone(), i.label.clone(), i.detail.clone(), i.off))
                .collect(),
        });
    };
    m.page = menu::Page::Profiles(0);
    snap(&mut m);
    m.page = menu::Page::Template(0);
    snap(&mut m);
    out
}
