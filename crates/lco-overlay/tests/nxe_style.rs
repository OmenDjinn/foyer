//! The plain overlay style of each theme (what is drawn when its guide cannot be) compiles with the interpreter, with nothing
//! of the app's library, and takes the controller-page fields. `OVERLAY_RENDER_DIR` keeps the pictures.

use lco_themes::loader::block_on;
use slint::{ModelRc, VecModel};
use slint_interpreter::{
    Compiler, ComponentHandle, ComponentInstance, DiagnosticLevel, Struct, Value,
};
use std::rc::Rc;

/// One row of contract v3.
#[allow(clippy::too_many_arguments)]
fn row3(
    id: &str,
    label: &str,
    detail: &str,
    off: bool,
    pad: bool,
    wireless: bool,
    slot: i32,
    up: bool,
    down: bool,
    ident: bool,
    family: &str,
) -> Value {
    Value::Struct(Struct::from_iter([
        ("id".to_string(), Value::String(id.into())),
        ("label".to_string(), Value::String(label.into())),
        ("enabled".to_string(), Value::Bool(label != "None")),
        ("detail".to_string(), Value::String(detail.into())),
        ("off".to_string(), Value::Bool(off)),
        ("pad".to_string(), Value::Bool(pad)),
        ("wireless".to_string(), Value::Bool(wireless)),
        ("slot".to_string(), Value::Number(slot as f64)),
        ("up".to_string(), Value::Bool(up)),
        ("down".to_string(), Value::Bool(down)),
        ("ident".to_string(), Value::Bool(ident)),
        ("family".to_string(), Value::String(family.into())),
    ]))
}

#[test]
fn nxe_style_compiles_and_takes_new_fields() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../nxe/nxe/overlay/overlay.slint");
    let r = block_on(Compiler::default().build_from_path(&path));
    let errs: Vec<String> = r
        .diagnostics()
        .filter(|d| d.level() == DiagnosticLevel::Error)
        .map(|d| d.to_string())
        .collect();
    assert!(errs.is_empty(), "{errs:?}");
    let ui = r
        .component("NxeOverlay")
        .expect("component")
        .create()
        .expect("create");
    let row = |id: &str, label: &str, detail: &str, off, pad, wireless| {
        row3(
            id, label, detail, off, pad, wireless, 0, false, false, false, "",
        )
    };
    let m = Rc::new(VecModel::from(vec![
        row3(
            "p1", "Pad one", "Player 1", false, true, true, 1, false, false, true, "xbox",
        ),
        row("p2", "Pad two", "Ignored", true, true, false),
    ]));
    ui.set_property("items", Value::Model(ModelRc::from(m)))
        .unwrap();
    ui.set_property("page", Value::String("controllers".into()))
        .unwrap();
    ui.set_property("heading", Value::String("Controllers".into()))
        .unwrap();
    ui.set_property("hint", Value::String("hint".into()))
        .unwrap();
    ui.set_property("current", Value::Number(1.0)).unwrap();
    ui.set_property("current", Value::Number(2.0)).unwrap();
    ui.set_property("cell", Value::Number(3.0)).unwrap();
    ui.set_property("glyphs", Value::String("playstation".into()))
        .unwrap();
    assert_eq!(
        ui.get_property("page").unwrap(),
        Value::String("controllers".into())
    );
}

// ---- renders ----

use slint::platform::software_renderer::{
    MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType,
};
use std::cell::Cell;

const W: u32 = 1920;
const H: u32 = 1080;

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

/// A PNG with stored (uncompressed) deflate blocks: no dependency needed.
fn png(w: u32, h: u32, rgb: &[u8]) -> Vec<u8> {
    fn crc(data: &[u8]) -> u32 {
        let mut c = !0u32;
        for &b in data {
            c ^= b as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 {
                    0xedb88320 ^ (c >> 1)
                } else {
                    c >> 1
                };
            }
        }
        !c
    }
    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend((data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend(data);
        out.extend(&body);
        out.extend(crc(&body).to_be_bytes());
    }
    let mut raw = Vec::with_capacity((w as usize * 3 + 1) * h as usize);
    for y in 0..h as usize {
        raw.push(0);
        raw.extend(&rgb[y * w as usize * 3..(y + 1) * w as usize * 3]);
    }
    let mut z = vec![0x78, 0x01];
    let mut chunks = raw.chunks(65535).peekable();
    while let Some(c) = chunks.next() {
        z.push(chunks.peek().is_none() as u8);
        z.extend((c.len() as u16).to_le_bytes());
        z.extend((!(c.len() as u16)).to_le_bytes());
        z.extend(c);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &x in &raw {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    z.extend(((b << 16) | a).to_be_bytes());
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    let mut ihdr = Vec::new();
    ihdr.extend(w.to_be_bytes());
    ihdr.extend(h.to_be_bytes());
    ihdr.extend([8, 2, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}

#[test]
fn nxe_style_renders_frames() {
    renders_frames("nxe/nxe");
}

#[test]
fn lumen_style_renders_frames() {
    renders_frames("themes/lumen");
}

#[test]
fn iris_style_renders_frames() {
    renders_frames("themes/iris");
}

/// The middle of the menu: Iris has it at the right side, the others in the middle of the window.
fn slab(theme: &str) -> (usize, usize) {
    let x = if theme == "themes/iris" { 1558 } else { W / 2 };
    (x as usize, (H / 2) as usize)
}

/// The plain style of `theme` (its folder in the repo), and where its pictures go.
fn plain(
    theme: &str,
) -> (
    slint_interpreter::ComponentInstance,
    Option<std::path::PathBuf>,
) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(theme)
        .join("overlay/overlay.slint");
    let r = block_on(Compiler::default().build_from_path(&path));
    assert!(
        !r.has_errors(),
        "{:?}",
        r.diagnostics().map(|d| d.to_string()).collect::<Vec<_>>()
    );
    // the last one in the file, as the host takes it
    let name = r.component_names().last().unwrap().to_string();
    let ui = r.component(&name).unwrap().create().unwrap();
    let dir = std::env::var_os("OVERLAY_RENDER_DIR")
        .map(|d| std::path::PathBuf::from(d).join(theme.rsplit('/').next().unwrap()));
    (ui, dir)
}

fn renders_frames(theme: &str) {
    let win = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Mock(win.clone()))).unwrap();
    win.set_size(slint::PhysicalSize::new(W, H));
    let (ui, dir) = plain(theme);
    ui.show().unwrap();
    let row = |id: &str, label: &str, detail: &str, off, pad, wireless| {
        row3(
            id, label, detail, off, pad, wireless, 0, false, false, false, "",
        )
    };
    let main = |ui: &slint_interpreter::ComponentInstance| {
        let m = Rc::new(VecModel::from(vec![
            row("resume", "Resume game", "", false, false, false),
            row("ctl", "Controllers", "3", false, false, false),
            row("shot", "Take a screenshot", "", false, false, false),
            row("quit", "Close the game", "", false, false, false),
        ]));
        ui.set_property("items", Value::Model(ModelRc::from(m)))
            .unwrap();
        ui.set_property("page", Value::String("".into())).unwrap();
        ui.set_property("heading", Value::String("".into()))
            .unwrap();
    };
    let pads = |ui: &slint_interpreter::ComponentInstance, fam: &str| {
        let slot = |n: i32| {
            row3(
                &format!("slot-{n}"),
                "None",
                &format!("Player {n}"),
                false,
                false,
                false,
                n,
                false,
                false,
                false,
                "",
            )
        };
        let (one, two) = if fam == "playstation" {
            (
                "DualSense Wireless Controller",
                "DualShock 4 (as a DualSense)",
            )
        } else {
            ("Xbox Wireless Controller", "Generic Xbox Pad")
        };
        let m = Rc::new(VecModel::from(vec![
            row3(
                "p1", one, "Player 1", false, true, true, 1, false, true, true, fam,
            ),
            row3(
                "p2", two, "Player 2", false, true, false, 2, true, false, true, fam,
            ),
            slot(3),
            slot(4),
            row3(
                "p3",
                "Generic Gamepad with a long name that does not fit",
                "Ignored",
                true,
                true,
                false,
                0,
                false,
                false,
                false,
                "xbox",
            ),
        ]));
        ui.set_property("items", Value::Model(ModelRc::from(m)))
            .unwrap();
        ui.set_property("page", Value::String("controllers".into()))
            .unwrap();
        ui.set_property("heading", Value::String("Controllers".into()))
            .unwrap();
        ui.set_property("glyphs", Value::String(fam.into()))
            .unwrap();
    };
    ui.set_property("game-title", Value::String("Resident Evil Requiem".into()))
        .unwrap();
    ui.set_property("clock", Value::String("21:47".into()))
        .unwrap();
    ui.set_property("open", Value::Bool(true)).unwrap();

    let frame = |name: &str| {
        // let the animations finish: the mock clock jumps, the timers and animations follow
        for _ in 0..3 {
            NOW.with(|n| n.set(n.get() + 400));
            slint::platform::update_timers_and_animations();
        }
        let mut buf = vec![PremultipliedRgbaColor::default(); (W * H) as usize];
        let drawn = win.draw_if_needed(|renderer| {
            renderer.render(&mut buf, W as usize);
        });
        assert!(drawn, "{name}: nothing drawn");
        // the middle of the slab must differ from the transparent background
        let (cx, cy) = slab(theme);
        let mut painted = 0;
        for y in cy - 100..cy + 100 {
            for x in cx - 200..cx + 200 {
                if buf[y * W as usize + x].alpha > 0 {
                    painted += 1;
                }
            }
        }
        assert!(
            painted > 20_000,
            "{name}: only {painted} painted pixels in the slab area"
        );
        if let Some(d) = &dir {
            std::fs::create_dir_all(d).unwrap();
            // over a flat game-like backdrop, so the dim layer and the halo show
            let mut rgb = Vec::with_capacity(buf.len() * 3);
            for p in &buf {
                let a = p.alpha as u32;
                for (c, bg) in [(p.red, 70u32), (p.green, 90), (p.blue, 60)] {
                    rgb.push((c as u32 + bg * (255 - a) / 255).min(255) as u8);
                }
            }
            std::fs::write(d.join(format!("{name}.png")), png(W, H, &rgb)).unwrap();
        }
    };

    main(&ui);
    ui.set_property("current", Value::Number(1.0)).unwrap();
    frame("1-main");

    let at = |ui: &slint_interpreter::ComponentInstance, row: f64, cell: f64| {
        ui.set_property("current", Value::Number(row)).unwrap();
        ui.set_property("cell", Value::Number(cell)).unwrap();
    };
    pads(&ui, "xbox");
    at(&ui, 0.0, 0.0);
    frame("2-player1-row");
    at(&ui, 0.0, 1.0);
    frame("3-player1-down");
    at(&ui, 1.0, 2.0);
    frame("4-player2-up");
    at(&ui, 1.0, 3.0);
    frame("5-player2-identify");
    at(&ui, 4.0, 0.0);
    frame("6-pad-off");
    pads(&ui, "playstation");
    at(&ui, 0.0, 0.0);
    frame("8-playstation");
    // the longest note the controllers page shows: it has to fit beside the heading
    ui.set_property(
        "status",
        Value::String(lco_desktop::pad_page::NO_OFF.into()),
    )
    .unwrap();
    frame("9-status");
}

#[test]
fn nxe_style_renders_the_layout_pages() {
    renders_the_layout_pages("nxe/nxe");
}

#[test]
fn lumen_style_renders_the_layout_pages() {
    renders_the_layout_pages("themes/lumen");
}

#[test]
fn iris_style_renders_the_layout_pages() {
    renders_the_layout_pages("themes/iris");
}

/// The layout profile pages (the profiles of a slot, the templates), as the menu fills them, in the
/// Xbox and the PlayStation family.
fn renders_the_layout_pages(theme: &str) {
    let win = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Mock(win.clone()))).unwrap();
    win.set_size(slint::PhysicalSize::new(W, H));
    let (ui, dir) = plain(theme);
    ui.show().unwrap();
    ui.set_property("game-title", Value::String("Resident Evil Requiem".into()))
        .unwrap();
    ui.set_property("clock", Value::String("21:47".into()))
        .unwrap();
    ui.set_property("open", Value::Bool(true)).unwrap();

    let frame = |name: &str| {
        for _ in 0..3 {
            NOW.with(|n| n.set(n.get() + 400));
            slint::platform::update_timers_and_animations();
        }
        let mut buf = vec![PremultipliedRgbaColor::default(); (W * H) as usize];
        assert!(
            win.draw_if_needed(|renderer| {
                renderer.render(&mut buf, W as usize);
            }),
            "{name}: nothing drawn"
        );
        let (cx, cy) = slab(theme);
        let mut painted = 0;
        for y in cy - 100..cy + 100 {
            for x in cx - 200..cx + 200 {
                if buf[y * W as usize + x].alpha > 0 {
                    painted += 1;
                }
            }
        }
        assert!(
            painted > 20_000,
            "{name}: only {painted} painted pixels in the slab area"
        );
        if let Some(d) = &dir {
            std::fs::create_dir_all(d).unwrap();
            let mut rgb = Vec::with_capacity(buf.len() * 3);
            for p in &buf {
                let a = p.alpha as u32;
                for (c, bg) in [(p.red, 70u32), (p.green, 90), (p.blue, 60)] {
                    rgb.push((c as u32 + bg * (255 - a) / 255).min(255) as u8);
                }
            }
            std::fs::write(d.join(format!("{name}.png")), png(W, H, &rgb)).unwrap();
        }
    };

    // a row as the menu builds it on the layout pages
    let line = |id: &str, label: &str, detail: &str, off: bool, fam: &str| {
        Value::Struct(Struct::from_iter([
            ("id".to_string(), Value::String(id.into())),
            ("label".to_string(), Value::String(label.into())),
            ("enabled".to_string(), Value::Bool(true)),
            ("detail".to_string(), Value::String(detail.into())),
            ("off".to_string(), Value::Bool(off)),
            ("pad".to_string(), Value::Bool(false)),
            ("wireless".to_string(), Value::Bool(false)),
            ("slot".to_string(), Value::Number(0.0)),
            ("up".to_string(), Value::Bool(false)),
            ("down".to_string(), Value::Bool(false)),
            ("ident".to_string(), Value::Bool(false)),
            ("family".to_string(), Value::String(fam.into())),
        ]))
    };
    let page = |rows: Vec<Value>, name: &str, heading: &str, status: &str, fam: &str, cur: f64| {
        ui.set_property(
            "items",
            Value::Model(ModelRc::from(Rc::new(VecModel::from(rows)))),
        )
        .unwrap();
        ui.set_property("page", Value::String(name.into())).unwrap();
        ui.set_property("heading", Value::String(heading.into()))
            .unwrap();
        ui.set_property("status", Value::String(status.into()))
            .unwrap();
        ui.set_property("glyphs", Value::String(fam.into()))
            .unwrap();
        ui.set_property("current", Value::Number(cur)).unwrap();
        ui.set_property("cell", Value::Number(0.0)).unwrap();
    };
    for (fam, tag) in [("xbox", "xbox"), ("playstation", "ps")] {
        let pages = lco_overlay::preview_profile_pages(fam);
        let names: Vec<&str> = pages.iter().map(|p| p.name).collect();
        assert_eq!(names, ["profiles", "profile-template"]);
        for (n, pg) in pages.iter().enumerate() {
            // what the footer shows: a status wins over the key legend
            let footer = if pg.status.is_empty() {
                pg.hint.as_str()
            } else {
                pg.status.as_str()
            };
            assert!(
                footer.contains("Back"),
                "{}: footer {footer:?} has no key legend",
                pg.name
            );
            assert!(
                pg.legend.iter().any(|k| k.0 == "b"),
                "{}: no legend",
                pg.name
            );
            assert_eq!(pg.note, "Applies when you close this menu");
            let rows: Vec<Value> = pg
                .rows
                .iter()
                .map(|(id, label, detail, off)| line(id, label, detail, *off, pg.family))
                .collect();
            let cur = pg.cur as f64;
            let legend: Vec<Value> = pg
                .legend
                .iter()
                .map(|(k, t)| {
                    Value::Struct(Struct::from_iter([
                        ("key".to_string(), Value::String((*k).into())),
                        ("text".to_string(), Value::String(t.as_str().into())),
                    ]))
                })
                .collect();
            ui.set_property(
                "legend",
                Value::Model(ModelRc::from(Rc::new(VecModel::from(legend)))),
            )
            .unwrap();
            ui.set_property("note", Value::String(pg.note.into()))
                .unwrap();
            page(rows, pg.name, &pg.heading, &pg.status, pg.family, cur);
            frame(&format!("{}-{tag}-{}", 10 + n, pg.name));
        }
    }
}

// ---- the signs of the key legend ----

type Keys = [(&'static str, String)];

/// The controllers page as the real menu fills it, the bar on its first row: a wireless pad on player 1 (its `key`
/// says whose make it is) and empty slots, which have no `family` of their own (`empty` gives them one). Gives the
/// rows and the keys of the legend.
fn controllers_page(key: &str, empty: &str) -> (Vec<Value>, Vec<(&'static str, String)>) {
    use lco_desktop::inputplumber::{Pad, State};
    let mut page = lco_desktop::pad_page::PadPage::new();
    page.apply(Ok(State {
        managing: true,
        pads: vec![Pad {
            path: "/p/1".into(),
            name: "Pad".into(),
            key: key.into(),
            on: true,
            wireless: true,
            rumble: true,
            ..Pad::default()
        }],
    }));
    let rows = page
        .rows()
        .iter()
        .map(|r| {
            let family = if r.family.is_empty() {
                empty
            } else {
                &r.family
            };
            row3(
                &r.id, &r.label, &r.detail, r.off, r.pad, r.wireless, r.slot, r.up, r.down,
                r.ident, family,
            )
        })
        .collect();
    (rows, page.legend(0))
}

/// The open controllers page on a hidden window.
struct Stage {
    win: Rc<MinimalSoftwareWindow>,
    ui: ComponentInstance,
}

impl Stage {
    fn new() -> Stage {
        let win = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Mock(win.clone()))).unwrap();
        win.set_size(slint::PhysicalSize::new(W, H));
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../nxe/nxe/overlay/overlay.slint");
        let r = block_on(Compiler::default().build_from_path(&path));
        assert!(
            !r.has_errors(),
            "{:?}",
            r.diagnostics().map(|d| d.to_string()).collect::<Vec<_>>()
        );
        let ui = r.component("NxeOverlay").unwrap().create().unwrap();
        ui.show().unwrap();
        ui.set_property("open", Value::Bool(true)).unwrap();
        ui.set_property("page", Value::String("controllers".into()))
            .unwrap();
        Stage { win, ui }
    }

    /// The picture with these rows (the bar on the first), these keys and this look of the pad last used.
    fn draw(&self, rows: &[Value], keys: &Keys, look: &str) -> Vec<[u8; 4]> {
        let list = |v: Vec<Value>| Value::Model(ModelRc::from(Rc::new(VecModel::from(v))));
        let legend = keys
            .iter()
            .map(|(k, t)| {
                Value::Struct(Struct::from_iter([
                    ("key".to_string(), Value::String((*k).into())),
                    ("text".to_string(), Value::String(t.as_str().into())),
                ]))
            })
            .collect();
        self.ui.set_property("items", list(rows.to_vec())).unwrap();
        self.ui.set_property("legend", list(legend)).unwrap();
        self.ui
            .set_property("glyphs", Value::String(look.into()))
            .unwrap();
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

    /// What the keys add to that picture: the pixels, each with its place.
    fn legend(&self, rows: &[Value], keys: &Keys, look: &str) -> Vec<(usize, [u8; 4])> {
        let bare = self.draw(rows, &[], look);
        let mut seen: Vec<_> = self
            .draw(rows, keys, look)
            .into_iter()
            .enumerate()
            .collect();
        seen.retain(|(i, p)| bare[*i] != *p);
        seen
    }
}

/// One key with nothing written after it.
fn key(k: &'static str) -> [(&'static str, String); 1] {
    [(k, String::new())]
}

/// The legend has the letters or signs of the pad in hand, for every look the host names (`prompt_family`). With the
/// Nintendo layout the menu's A is the button that has B printed on it, and its X the one that has Y: the page looks as
/// on the plain pad with those keys exchanged, its lights and L1 R1 too. Whose row the bar is on does not matter.
#[test]
fn nxe_style_draws_the_keys_as_the_pad_in_hand_has_them() {
    use lco_desktop::inputplumber::{Pad, PadPrefs, prompt_family};
    use lco_desktop::layout::PadOpts;
    let stage = Stage::new();
    let swap = PadOpts {
        nintendo: true,
        ..PadOpts::default()
    };
    let dots = PadPrefs {
        universal_glyphs: true,
        ..PadPrefs::default()
    };
    let (sony, xbox) = ("054c:0ce6@a", "045e:028e@b");
    for (hand, other, make) in [(sony, xbox, "playstation"), (xbox, sony, "xbox")] {
        let pad = Pad {
            key: hand.into(),
            ..Pad::default()
        };
        let plain = prompt_family(&pad, None, None);
        let swapped = prompt_family(&pad, Some(&swap), None);
        let (rows, keys) = controllers_page(hand, "");
        let exchanged: Vec<_> = keys
            .iter()
            .map(|(k, t)| {
                let k = match *k {
                    "a" => "b",
                    "b" => "a",
                    "x" => "y",
                    "y" => "x",
                    k => k,
                };
                (k, t.clone())
            })
            .collect();
        let want = stage.draw(&rows, &exchanged, plain);
        assert!(
            stage.draw(&rows, &keys, plain) != want,
            "{plain}: the two orders look the same"
        );
        assert!(
            stage.draw(&rows, &keys, swapped) == want,
            "{swapped}: not the keys of that pad"
        );
        let (others, _) = controllers_page(other, "");
        let (named, _) = controllers_page(hand, make);
        for look in [plain, swapped] {
            assert!(
                stage.legend(&others, &keys, look) == stage.legend(&rows, &keys, look),
                "{look}: other keys on the row of another pad"
            );
            assert!(
                stage.draw(&rows, &[], look) == stage.draw(&named, &[], look),
                "{look}: an empty slot has the light of another make"
            );
        }
    }
    // what is printed on the two makes: nothing alike, and only the Xbox A is a green button
    let (rows, keys) = controllers_page(xbox, "");
    for k in ["a", "b", "x", "y", "pages"] {
        assert!(
            stage.legend(&rows, &key(k), "xbox") != stage.legend(&rows, &key(k), "playstation"),
            "{k}: the same on both makes"
        );
    }
    let green = |look: &str| {
        let a = stage.legend(&rows, &key("a"), look);
        a.iter()
            .any(|(_, [r, g, b, _])| g.saturating_sub(*r) > 40 && g.saturating_sub(*b) > 40)
    };
    assert!(green("xbox"), "no Xbox A");
    assert!(!green("playstation"), "an Xbox A on a Sony pad");
    // this style has no art for the four dots: the Xbox letters, as the theme API says
    let look = prompt_family(&Pad::default(), None, Some(&dots));
    assert!(
        stage.draw(&rows, &keys, look) == stage.draw(&rows, &keys, "xbox"),
        "{look}: not the Xbox letters"
    );
}

/// Start (the controllers page: "Settings") has a sign of its own, the same on every pad.
#[test]
fn nxe_style_draws_start_as_start() {
    let stage = Stage::new();
    let (rows, _) = controllers_page("045e:028e@b", "");
    let start = stage.legend(&rows, &key("start"), "xbox");
    assert!(
        start.iter().any(|(_, p)| p[..3].iter().all(|c| *c >= 235)),
        "no white arrow"
    );
    for look in [
        "xbox",
        "playstation",
        "playstation-swapped",
        "nintendo",
        "universal",
    ] {
        assert!(
            stage.legend(&rows, &key("start"), look) == start,
            "{look}: another Start"
        );
        for k in ["a", "b", "x", "y", "pages"] {
            assert!(
                stage.legend(&rows, &key(k), look) != start,
                "{look}: Start looks like {k}"
            );
        }
    }
}
