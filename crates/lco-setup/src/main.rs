//! foyer-setup: the window. SPDX-License-Identifier: GPL-3.0-only

mod ui;

use gtk4::prelude::*;
use gtk4::{gio, glib};
use lco_setup::demo;
use lco_setup::host::{Host, Pc};
use lco_setup::wizard::Wizard;
use std::cell::{Cell, RefCell};
use std::ffi::OsString;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use ui::app::{App, Made};
use ui::steps::Step;

type Env = Vec<(OsString, OsString)>;

const ID: &str = "org.lutrisconsole.Setup";
const ROOT: &str = "Foyer Setup does not run as root. Start it as yourself; it asks for your password in its terminal when a command needs it.";
const HELP: &str = "foyer-setup: sets up Foyer on this PC.

  --help      this text
  --version   the version";

/// For tests and the packaging; not part of the help.
#[derive(Default)]
struct Options {
    demo: Option<String>,
    pictures: Option<PathBuf>,
    size: Option<(i32, i32)>,
    steps: Option<PathBuf>,
    text_scale: Option<f64>,
    /// The AppImage's start file opened the wizard on its own, not because somebody asked for it.
    by_itself: bool,
}

enum Ask {
    Run(Options),
    Print(String),
}

fn options(args: &[String]) -> Result<Ask, String> {
    let mut o = Options::default();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or(format!("{arg} needs a value"));
        match arg.as_str() {
            "--help" | "-h" => return Ok(Ask::Print(HELP.into())),
            "--version" | "-V" => {
                return Ok(Ask::Print(format!(
                    "foyer-setup {}",
                    env!("CARGO_PKG_VERSION")
                )));
            }
            "--demo" => {
                let name = value()?.clone();
                if !demo::NAMES.contains(&name.as_str()) {
                    return Err(format!(
                        "no demo \"{name}\"; there are: {}",
                        demo::NAMES.join(", ")
                    ));
                }
                o.demo = Some(name);
            }
            "--pictures" => o.pictures = Some(value()?.into()),
            "--size" => {
                o.size = Some(ui::steps::parse_size(value()?).ok_or("--size is WIDTHxHEIGHT")?);
            }
            "--by-itself" => o.by_itself = true,
            "--steps" => o.steps = Some(value()?.into()),
            "--text-scale" => {
                let scale: f64 = value()?.parse().map_err(|_| "--text-scale is a number")?;
                o.text_scale = Some(scale.clamp(0.8, 2.5));
            }
            _ => return Err(format!("unknown option {arg}")),
        }
    }
    Ok(Ask::Run(o))
}

/// The PC the wizard looks at. A demo is a made-up one.
fn made(name: Option<&str>, env: &Env) -> Made {
    let host: Arc<dyn Host> = match name {
        Some(name) => demo::named(name),
        None => Arc::new(Pc::new(env.clone())),
    };
    Made {
        wizard: Wizard::new(host.clone()),
        host,
        demo: name.is_some(),
    }
}

/// The pages of `--pictures`, as steps.
fn every_page(dir: &Path) -> Vec<Step> {
    let mut steps = Vec::new();
    for page in lco_setup::model::PAGES {
        let slug = page.name().to_lowercase().replace(' ', "-");
        let file = dir.join(format!("{:02}-{slug}.png", page.number()));
        steps.push(Step::Page(page));
        steps.push(Step::Picture(file.to_string_lossy().into_owned()));
    }
    steps
}

/// A folder of the program's own to stand in for the configuration folder, so that the user's style sheet and theme
/// are not read. Only the text size is carried over.
fn own_config(env: &Env) -> std::io::Result<PathBuf> {
    let var = |name: &str| {
        env.iter()
            .find(|(k, v)| k == name && !v.is_empty())
            .map(|(_, v)| PathBuf::from(v))
    };
    let dir = var("XDG_RUNTIME_DIR")
        .filter(|p| p.is_dir())
        .unwrap_or_else(std::env::temp_dir)
        // SAFETY: getuid cannot fail.
        .join(format!("foyer-setup-gtk-{}", unsafe { libc::getuid() }));
    let gtk = dir.join("gtk-4.0");
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&gtk)?;
    let real = var("XDG_CONFIG_HOME").or_else(|| var("HOME").map(|h| h.join(".config")));
    let Some(real) = real else {
        return Ok(dir);
    };
    let theirs = std::fs::read_to_string(real.join("gtk-4.0/settings.ini")).unwrap_or_default();
    let mut ours = String::from("[Settings]\n");
    for line in theirs.lines() {
        if line.trim_start().starts_with("gtk-xft-dpi") {
            ours.push_str(line);
            ours.push('\n');
        }
    }
    std::fs::write(gtk.join("settings.ini"), ours)?;
    // GNOME keeps its larger-text setting here.
    let dconf = dir.join("dconf");
    if real.join("dconf").is_dir() && dconf.symlink_metadata().is_err() {
        std::os::unix::fs::symlink(real.join("dconf"), dconf)?;
    }
    Ok(dir)
}

/// What GTK needs for itself, in this process only. Call before anything else starts a thread.
fn prepare_gtk(env: &Env, image: Option<&Path>) {
    let own = own_config(env);
    // SAFETY: the program has one thread so far.
    unsafe {
        std::env::set_var("GTK_THEME", "Default:dark");
        if let Some(image) = image {
            std::env::set_var(
                "GIO_MODULE_DIR",
                image.join("usr/share/foyer-setup/gio-modules"),
            );
            std::env::set_var(
                "GSETTINGS_SCHEMA_DIR",
                image.join("usr/share/foyer-setup/schemas"),
            );
            // without it no SVG shows, GTK's own icons included
            std::env::set_var(
                "GDK_PIXBUF_MODULE_FILE",
                image.join("usr/share/foyer-setup/loaders.cache"),
            );
        }
        match own {
            Ok(dir) => {
                let before = std::env::var_os("XDG_CONFIG_HOME");
                std::env::set_var("XDG_CONFIG_HOME", dir);
                // GLib keeps this answer; everything else reads the user's own folder again.
                let _ = glib::user_config_dir();
                match before {
                    Some(v) => std::env::set_var("XDG_CONFIG_HOME", v),
                    None => std::env::remove_var("XDG_CONFIG_HOME"),
                }
            }
            Err(error) => eprintln!("foyer-setup: own settings folder: {error}"),
        }
    }
}

fn refuse_root() -> glib::ExitCode {
    eprintln!("{ROOT}");
    if gtk4::init().is_ok() {
        let words = gtk4::Label::builder()
            .label(ROOT)
            .wrap(true)
            .max_width_chars(48)
            .margin_top(28)
            .margin_bottom(28)
            .margin_start(28)
            .margin_end(28)
            .build();
        let window = gtk4::Window::builder()
            .title("Foyer Setup")
            .child(&words)
            .build();
        let done = glib::MainLoop::new(None, false);
        let quit = done.clone();
        window.connect_close_request(move |_| {
            quit.quit();
            glib::Propagation::Proceed
        });
        window.present();
        done.run();
    }
    glib::ExitCode::FAILURE
}

fn main() -> glib::ExitCode {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let o = match options(&args) {
        Ok(Ask::Run(o)) => o,
        Ok(Ask::Print(text)) => {
            println!("{text}");
            return glib::ExitCode::SUCCESS;
        }
        Err(why) => {
            eprintln!("foyer-setup: {why}");
            return glib::ExitCode::from(2);
        }
    };
    let mut steps = match &o.steps {
        Some(file) => {
            let parsed = std::fs::read_to_string(file)
                .map_err(|e| e.to_string())
                .and_then(|text| ui::steps::parse(&text));
            match parsed {
                Ok(steps) => Some(steps),
                Err(why) => {
                    eprintln!("foyer-setup: {}: {why}", file.display());
                    return glib::ExitCode::from(2);
                }
            }
        }
        None => None,
    };
    if let Some(dir) = &o.pictures {
        if let Err(error) = std::fs::create_dir_all(dir) {
            eprintln!("foyer-setup: {}: {error}", dir.display());
            return glib::ExitCode::from(2);
        }
        steps.get_or_insert_default().extend(every_page(dir));
    }

    // SAFETY: geteuid cannot fail.
    if unsafe { libc::geteuid() } == 0 {
        return refuse_root();
    }

    let image = std::env::var_os("FOYER_SETUP_IMAGE").map(PathBuf::from);
    let env: Env = std::env::vars_os()
        .filter(|(k, _)| !k.as_encoded_bytes().starts_with(b"FOYER_SETUP_"))
        .collect();
    prepare_gtk(&env, image.as_deref());
    ui::style::add_fonts(image.as_deref());

    glib::set_prgname(Some(ID));
    glib::set_application_name("Foyer Setup");
    let testing = o.demo.is_some() || steps.is_some();
    let flags = if testing {
        gio::ApplicationFlags::NON_UNIQUE
    } else {
        gio::ApplicationFlags::FLAGS_NONE
    };
    let application = gtk4::Application::new(Some(ID), flags);
    let running: Rc<RefCell<Option<Rc<App>>>> = Rc::default();
    let failed = Rc::new(Cell::new(false));
    let (held, broke) = (running.clone(), failed.clone());
    application.connect_activate(move |application| {
        // A second start only brings the first one to the front.
        if let Some(app) = held.borrow().as_ref() {
            app.window.window.present();
            return;
        }
        // the wizard speaks English on every PC: GTK would mirror it for a system in Arabic or Hebrew
        gtk4::Widget::set_default_direction(gtk4::TextDirection::Ltr);
        let mut made = made(o.demo.as_deref(), &env);
        if o.by_itself {
            made.wizard.opened_by_itself();
        }
        let desktop_scale = lco_setup::wizard::gnome_text_scale(made.host.as_ref());
        let app = match App::new(application, made, env.clone()) {
            Ok(app) => app,
            Err(error) => {
                eprintln!("foyer-setup: could not set up the terminal: {error}");
                broke.set(true);
                return;
            }
        };
        let weak = Rc::downgrade(&app);
        ui::style::install(o.text_scale.or(desktop_scale), move |scale| {
            if let Some(app) = weak.upgrade() {
                app.set_text_scale(scale);
            }
        });
        if let Some((w, h)) = o.size {
            app.window.window.set_default_size(w, h);
        }
        app.start();
        if let Some(steps) = &steps {
            ui::runner::start(app.clone(), steps.clone(), broke.clone());
        }
        *held.borrow_mut() = Some(app);
    });
    let code = application.run_with_args::<&str>(&[]);
    // Lets the terminal take its own files away.
    running.borrow_mut().take();
    if failed.get() {
        glib::ExitCode::FAILURE
    } else {
        code
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_are_read_and_refused() {
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(
            matches!(options(&args(&["--version"])), Ok(Ask::Print(t)) if t.starts_with("foyer-setup "))
        );
        let Ok(Ask::Run(o)) = options(&args(&["--demo", "half", "--size", "1000x640"])) else {
            panic!("not read");
        };
        assert_eq!(
            (o.demo.as_deref(), o.size),
            (Some("half"), Some((1000, 640)))
        );
        assert!(options(&args(&["--demo", "nope"])).is_err());
        assert!(options(&args(&["--size"])).is_err());
        assert!(options(&args(&["--frobnicate"])).is_err());
        // what AppRun hands over when it opens the wizard on its own
        let Ok(Ask::Run(o)) = options(&args(&["--by-itself"])) else {
            panic!("not read");
        };
        assert!(o.by_itself && !HELP.contains("by-itself"));
    }
}
