//! The plain menu of Lumen and of Iris (`themes/<look>/overlay/overlay.slint`, drawn when the guide of the theme cannot be): each pad the
//! host names shows what is printed on the button that does the thing. `OVERLAY_RENDER_DIR` keeps a picture of each pad.

use lco_themes::loader::block_on;
use slint::platform::software_renderer::{
    MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType,
};
use slint::{ModelRc, VecModel};
use slint_interpreter::{Compiler, ComponentHandle, ComponentInstance, Struct, Value};
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

const W: u32 = 1280;
const H: u32 = 720;
/// Every kind of pad the host names (`lco_desktop::inputplumber::prompt_family`).
const PADS: [&str; 5] = [
    "xbox",
    "nintendo",
    "playstation",
    "playstation-swapped",
    "universal",
];

thread_local! {
    static NOW: Cell<u64> = const { Cell::new(0) };
}

struct Mock(Rc<MinimalSoftwareWindow>);
impl slint::platform::Platform for Mock {
    fn create_window_adapter(
        &self,
    ) -> Result<Rc<dyn slint::platform::WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
    fn duration_since_start(&self) -> std::time::Duration {
        std::time::Duration::from_millis(NOW.with(|n| n.get()))
    }
}

/// The open controllers page: one pad on player 1 with the cursor on it, whose make is `family`.
struct Stage {
    win: Rc<MinimalSoftwareWindow>,
    ui: ComponentInstance,
}

/// A picture for `OVERLAY_RENDER_DIR`, over a flat ground, so that the shade shows.
fn keep(drawn: &[[u8; 4]], name: &str) {
    let Some(d) = std::env::var_os("OVERLAY_RENDER_DIR").map(PathBuf::from) else {
        return;
    };
    std::fs::create_dir_all(&d).unwrap();
    let img = image::RgbImage::from_fn(W, H, |x, y| {
        let p = drawn[(y * W + x) as usize];
        let over = |c: u8, bg: u32| (c as u32 + bg * (255 - p[3] as u32) / 255).min(255) as u8;
        image::Rgb([over(p[0], 70), over(p[1], 90), over(p[2], 60)])
    });
    img.save(d.join(format!("{name}.png"))).unwrap();
}

fn list(v: Vec<Value>) -> Value {
    Value::Model(ModelRc::from(Rc::new(VecModel::from(v))))
}

fn text(s: &str) -> Value {
    Value::String(s.into())
}

impl Stage {
    fn new(look: &str) -> Stage {
        let win = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Mock(win.clone()))).unwrap();
        win.set_size(slint::PhysicalSize::new(W, H));
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../themes/{look}/overlay/overlay.slint"));
        let r = block_on(Compiler::default().build_from_path(&path));
        assert!(
            !r.has_errors(),
            "{:?}",
            r.diagnostics().map(|d| d.to_string()).collect::<Vec<_>>()
        );
        let name = r.component_names().last().unwrap().to_string();
        let ui = r.component(&name).unwrap().create().unwrap();
        ui.show().unwrap();
        ui.set_property("open", Value::Bool(true)).unwrap();
        ui.set_property("page", text("controllers")).unwrap();
        let stage = Stage { win, ui };
        stage.row_of("");
        stage
    }

    fn row_of(&self, family: &str) {
        let row = Struct::from_iter([
            ("id".to_string(), text("p1")),
            ("label".to_string(), text("Pad")),
            ("enabled".to_string(), Value::Bool(true)),
            ("detail".to_string(), text("Player 1")),
            ("off".to_string(), Value::Bool(false)),
            ("pad".to_string(), Value::Bool(true)),
            ("wireless".to_string(), Value::Bool(true)),
            ("slot".to_string(), Value::Number(1.0)),
            ("up".to_string(), Value::Bool(false)),
            ("down".to_string(), Value::Bool(true)),
            ("ident".to_string(), Value::Bool(true)),
            ("family".to_string(), text(family)),
        ]);
        self.ui
            .set_property("items", list(vec![Value::Struct(row)]))
            .unwrap();
    }

    /// The page of the menu itself: rows of words, with the cursor on the one `at`.
    fn rows(&self, words: &[(&str, &str)], at: usize) {
        let rows = words
            .iter()
            .map(|(label, detail)| {
                Value::Struct(Struct::from_iter([
                    ("id".to_string(), text(label)),
                    ("label".to_string(), text(label)),
                    ("enabled".to_string(), Value::Bool(true)),
                    ("detail".to_string(), text(detail)),
                ]))
            })
            .collect();
        self.ui.set_property("page", text("main")).unwrap();
        self.ui.set_property("items", list(rows)).unwrap();
        self.ui
            .set_property("current", Value::Number(at as f64))
            .unwrap();
    }

    fn draw(&self, keys: &[(&str, &str)], look: &str) -> Vec<[u8; 4]> {
        let legend = keys
            .iter()
            .map(|(k, t)| {
                Value::Struct(Struct::from_iter([
                    ("key".to_string(), text(k)),
                    ("text".to_string(), text(t)),
                ]))
            })
            .collect();
        self.ui.set_property("legend", list(legend)).unwrap();
        self.ui.set_property("glyphs", text(look)).unwrap();
        for _ in 0..3 {
            NOW.with(|n| n.set(n.get() + 400));
            slint::platform::update_timers_and_animations();
        }
        slint::platform::WindowAdapter::request_redraw(&*self.win);
        let mut buf = vec![PremultipliedRgbaColor::default(); (W * H) as usize];
        assert!(self.win.draw_if_needed(|renderer| {
            renderer.render(&mut buf, W as usize);
        }));
        buf.iter()
            .map(|p| [p.red, p.green, p.blue, p.alpha])
            .collect()
    }

    /// The picture with this one button in the legend.
    fn key(&self, key: &str, look: &str) -> Vec<[u8; 4]> {
        self.draw(&[(key, "")], look)
    }
}

fn the_plain_menu_names_the_button_that_does_the_thing(look: &str) {
    let s = Stage::new(look);
    let swap = [("a", "b"), ("b", "a"), ("x", "y"), ("y", "x")];
    for (exchanged, plain) in [("nintendo", "xbox"), ("playstation-swapped", "playstation")] {
        for (does, printed) in swap {
            assert!(
                s.key(does, exchanged) == s.key(printed, plain),
                "{exchanged}: {does} is not drawn as the button marked {printed}"
            );
            assert!(
                s.key(does, exchanged) != s.key(does, plain),
                "{exchanged}: {does} looks as on the plain pad"
            );
        }
        // the shoulders are called as before
        assert!(
            s.key("pages", exchanged) == s.key("pages", plain),
            "{exchanged}"
        );
    }
    assert!(s.key("pages", "xbox") != s.key("pages", "playstation"));
    // within a look no two buttons are alike, and start is the same on every pad
    let start = s.key("start", "xbox");
    for look in PADS {
        let faces: Vec<_> = ["a", "b", "x", "y", "pages", "start"]
            .iter()
            .map(|k| (k, s.key(k, look)))
            .collect();
        for (i, (k, one)) in faces.iter().enumerate() {
            for (l, other) in &faces[i + 1..] {
                assert!(one != other, "{look}: {k} looks like {l}");
            }
        }
        assert!(s.key("start", look) == start, "{look}: another start");
    }
    // four dots, no letter
    for k in ["a", "b", "x", "y"] {
        for other in &PADS[..4] {
            for l in ["a", "b", "x", "y"] {
                assert!(
                    s.key(k, "universal") != s.key(l, other),
                    "universal: {k} is the {l} of {other}"
                );
            }
        }
    }
}

/// The legend goes by the pad in hand (`glyphs`), not by the make of the pad whose row the cursor is on.
fn the_legend_goes_by_the_pad_in_hand(theme: &str) {
    let s = Stage::new(theme);
    let keys = [
        ("a", "Ignore"),
        ("pages", "Move"),
        ("y", "Profile"),
        ("x", "Turn off"),
        ("start", "Settings"),
        ("b", "Back"),
    ];
    for look in PADS {
        s.row_of("");
        let want = s.draw(&keys, look);
        for make in ["xbox", "playstation"] {
            s.row_of(make);
            assert!(
                s.draw(&keys, look) == want,
                "{look}: other buttons on the row of a pad of the make {make}"
            );
        }
        keep(&want, &format!("{theme}-plain-{look}"));
    }
}

/// However many rows there are, each has its place: the cursor on the last one lights up what no other row does, and nothing of the
/// list runs into the line of the keys (the lowest part of the window does not change with the row).
fn every_row_has_its_place(theme: &str) {
    let s = Stage::new(theme);
    s.ui.set_property(
        "game-title",
        text("A game with a name that is too long for the head of the menu beside the clock"),
    )
    .unwrap();
    s.ui.set_property("clock", text("21:47")).unwrap();
    let keys = [("a", "Select"), ("b", "Back")];
    for many in [1usize, 5, 14] {
        let words: Vec<(String, String)> = (0..many)
            .map(|i| {
                (
                    format!("Row {}", i + 1),
                    if i % 3 == 1 {
                        "On".into()
                    } else {
                        String::new()
                    },
                )
            })
            .collect();
        let words: Vec<(&str, &str)> = words
            .iter()
            .map(|(a, b)| (a.as_str(), b.as_str()))
            .collect();
        let mut seen: Vec<Vec<[u8; 4]>> = Vec::new();
        for at in 0..many {
            s.rows(&words, at);
            let now = s.draw(&keys, "xbox");
            for (i, before) in seen.iter().enumerate() {
                assert!(before != &now, "{many} rows: {at} looks like {i}");
                let foot = ((H - H / 12) * W) as usize;
                assert!(
                    before[foot..] == now[foot..],
                    "{many} rows: row {at} or {i} reaches into the foot"
                );
            }
            if at == many - 1 {
                keep(&now, &format!("{theme}-plain-{many}-rows"));
            }
            seen.push(now);
        }
    }
}

/// Each check in a thread of its own, which Slint wants, for each look.
macro_rules! looks {
    ($($look:ident)+) => { $(
        mod $look {
            #[test]
            fn the_plain_menu_names_the_button_that_does_the_thing() {
                super::the_plain_menu_names_the_button_that_does_the_thing(stringify!($look));
            }

            #[test]
            fn the_legend_goes_by_the_pad_in_hand() {
                super::the_legend_goes_by_the_pad_in_hand(stringify!($look));
            }

            #[test]
            fn every_row_has_its_place() {
                super::every_row_has_its_place(stringify!($look));
            }
        }
    )+ };
}
looks! { lumen iris }
