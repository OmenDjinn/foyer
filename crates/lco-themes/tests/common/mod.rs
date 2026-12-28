#![allow(dead_code)]
//! Fixture themes for the engine tests: a tiny `base` with all 32 screens, built on the shipped
//! `themes/lco/api.slint` (copied into a temp folder so tests can also break it).

use lco_themes::analyze::{Analysis, CheckOptions, analyze};
use lco_themes::discovery::ThemeRoots;
use lco_themes::headless;
use lco_themes::schema::ApiSchema;
use lco_themes::vocab;
use slint_interpreter::Value;
use std::path::{Path, PathBuf};

/// The workspace root.
pub fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The shipped `themes/` folder, canonicalised.
pub fn themes() -> PathBuf {
    repo().join("themes").canonicalize().unwrap()
}

pub fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let (p, t) = (e.path(), to.join(e.file_name()));
        if p.is_dir() {
            copy_dir(&p, &t);
        } else {
            std::fs::copy(&p, &t).unwrap();
        }
    }
}

/// Twenty sections of 250 games (260 in section 17, 240 in 19), keys `k<section>-<game>`, made from
/// the schema alone.
pub fn sections20(sc: &ApiSchema) -> Value {
    let secs = (0..20)
        .map(|x| {
            let n = match x {
                17 => 260,
                19 => 240,
                _ => 250,
            };
            let gs: Vec<Value> = (0..n)
                .map(|k| {
                    sc.row("Game")
                        .set("key", format!("k{x}-{k}"))
                        .set("name", format!("Game {x}-{k}"))
                        .build()
                })
                .collect();
            sc.row("Section")
                .set("id", format!("s{x}"))
                .set("title", format!("Section {x}"))
                .set("kind", "group")
                .set("count", gs.len() as i32)
                .set("games", gs)
                .build()
        })
        .collect();
    ApiSchema::model(secs)
}

pub struct Fx {
    pub tmp: tempfile::TempDir,
    pub themes: PathBuf,
    pub user: PathBuf,
    pub config: PathBuf,
}

pub fn screen_src(id: &str, text: &str) -> String {
    format!(
        "import {{ Nav }} from \"@lco/api.slint\";\nexport component Screen inherits Rectangle {{\n    width: 100%; height: 100%;\n    public function lco-focus() {{ fs.focus(); }}\n    fs := FocusScope {{ Text {{ text: \"{text}:{id}\"; }} }}\n}}\n"
    )
}

/// An entry file in the style of the scaffold with parameters used by the params tests.
pub fn entry_src(name: &str) -> String {
    let imports: String = vocab::screen_ids()
        .map(|s| {
            format!(
                "import {{ Screen as {}Screen }} from \"screens/{s}.slint\";\n",
                vocab::pascal(s)
            )
        })
        .collect();
    let mut body = String::new();
    for r in vocab::ROUTES {
        body += &format!(
            "        if Nav.route == \"{r}\" : {}Screen {{ }}\n",
            vocab::pascal(r)
        );
    }
    for l in vocab::LAYERS.iter().filter(|l| **l != "toast") {
        body += &format!(
            "        if Nav.layer == \"{l}\" : {}Screen {{ }}\n",
            vocab::pascal(l)
        );
    }
    format!(
        "import {{ Nav }} from \"@lco/api.slint\";\nexport * from \"@lco/api.slint\";\n{imports}\n\
         export component Theme inherits Window {{\n\
         \x20   in property <string> theme-name: \"{name}\";\n\
         \x20   in property <brush> accent: #ff00ff;\n\
         \x20   in property <bool> compact: false;\n\
         \x20   in property <float> density: 1.0;\n\
         \x20   public function lco-focus() {{ scope.focus(); }}\n\
         \x20   public function lco-clear-focus() {{ scope.clear-focus(); }}\n\
         \x20   scope := FocusScope {{\n\
         \x20       key-pressed(e) => {{\n\
         \x20           if e.text == Key.Escape {{ if Nav.layer != \"none\" {{ Nav.close-layer(); }} else {{ Nav.back(); }} return accept; }}\n\
         \x20           return reject;\n\
         \x20       }}\n{body}\
         \x20   }}\n}}\n"
    )
}

pub const BASE_TOML: &str = r##"id = "base"
name = "Base"
version = "1.0.0"
api = "1.0"
entry = "theme.slint"

[screens]
implemented = ["home", "library", "game"]

[[param]]
key = "accent"
label = "Accent"
kind = "color"
default = "#ff00ff"

[[param]]
key = "compact"
label = "Compact"
kind = "toggle"
default = false

[[param]]
key = "density"
label = "Density"
kind = "slider"
default = 1.0
min = 0.5
max = 2.0

[[variant]]
id = "list"
label = "List"
default = true

[[variant]]
id = "tiles"
label = "Tiles"
params = { compact = true }

[[palette]]
id = "dracula"
label = "Dracula"
default = true
values = { accent = "#bd93f9" }

[[palette]]
id = "night"
label = "Night"
values = { accent = "#001122" }
"##;

impl Fx {
    pub fn new() -> Fx {
        let tmp = tempfile::tempdir().unwrap();
        let shipped = themes();
        let themes = tmp.path().join("themes");
        copy_dir(&shipped.join("lco"), &themes.join("lco"));
        let user = tmp.path().join("user");
        let config = tmp.path().join("config");
        std::fs::create_dir_all(&user).unwrap();
        let fx = Fx {
            tmp,
            themes,
            user,
            config,
        };
        fx.file(&fx.themes.join("base"), "theme.toml", BASE_TOML);
        fx.file(&fx.themes.join("base"), "theme.slint", &entry_src("base"));
        // the three components a scaffold over the real base imports (r16-TG-3)
        let b = fx.themes.join("base");
        fx.file(&b, "components/tk.slint", "export global Tk { out property <color> bg: #101010; out property <string> font: \"sans\"; }\n");
        fx.file(
            &b,
            "components/focus.slint",
            "export global FocusGen { in-out property <int> gen: 0; }\n",
        );
        fx.file(
            &b,
            "components/parts.slint",
            "export component ContextBar inherits Rectangle { }\n",
        );
        for id in vocab::screen_ids() {
            fx.file(
                &fx.themes.join("base"),
                &format!("screens/{id}.slint"),
                &screen_src(id, "base"),
            );
        }
        fx
    }

    pub fn file(&self, dir: &Path, rel: &str, content: &str) {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, content).unwrap();
    }

    pub fn roots(&self) -> ThemeRoots {
        ThemeRoots::new(vec![self.themes.clone()])
            .with_user(self.user.clone())
            .with_config(self.config.clone())
    }

    pub fn user_dir(&self, id: &str) -> PathBuf {
        self.user.join(id)
    }

    /// A user theme extending `extends` with its own entry file and a home screen.
    pub fn child(&self, id: &str, extends: &str) -> PathBuf {
        let d = self.user_dir(id);
        self.file(&d, "theme.toml", &format!("id = \"{id}\"\nname = \"{id}\"\nversion = \"1.0.0\"\napi = \"1.0\"\nentry = \"theme.slint\"\nextends = \"{extends}\"\n\n[screens]\nimplemented = [\"home\"]\n"));
        self.file(&d, "theme.slint", &entry_src(id));
        self.file(&d, "screens/home.slint", &screen_src("home", id));
        d
    }

    /// A theme with a hand-written manifest tail and entry source (for the broken ones).
    pub fn raw(&self, id: &str, manifest_extra: &str, entry: &str) -> PathBuf {
        let d = self.user_dir(id);
        self.file(&d, "theme.toml", &format!("id = \"{id}\"\nname = \"{id}\"\nversion = \"1.0.0\"\napi = \"1.0\"\nentry = \"theme.slint\"\n{manifest_extra}\n[screens]\nimplemented = []\n"));
        self.file(&d, "theme.slint", entry);
        d
    }

    pub fn check(&self, dir: &Path) -> Analysis {
        headless::init();
        analyze(
            &self.roots(),
            dir,
            &CheckOptions {
                instantiate: true,
                ..Default::default()
            },
        )
    }
}

/// The `lco-theme` binary with nothing of the caller's environment deciding where themes are
/// searched or whether the test hooks are on (r9-TC-14). A test that wants a hook sets it after.
pub fn cli() -> std::process::Command {
    let mut c = std::process::Command::new(env!("CARGO_BIN_EXE_lco-theme"));
    c.env_remove("LCO_THEMES_DIR")
        .env_remove("LCO_BUILTIN_THEMES")
        .env_remove("LCO_TEST_MODE")
        .env_remove("LCO_TEST_HANG_MS")
        .env_remove("LCO_TEST_PANIC")
        .env_remove("LCO_TEST_FAKE_COMPILE_MS");
    c
}

/// A test that measures the whole process (its heap, its resident memory) runs in a child process of
/// this test program that runs nothing else. True in that child: measure. Otherwise this starts the
/// child for the test `name`, fails when the child fails, and returns false.
pub fn alone(name: &str) -> bool {
    const CHILD: &str = "LCO_TEST_ALONE";
    if std::env::var(CHILD).as_deref() == Ok(name) {
        return true;
    }
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([name, "--exact", "--nocapture", "--test-threads=1"])
        .env(CHILD, name)
        .output()
        .unwrap();
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    // "1 passed": a name that matches no test would run nothing and exit with 0
    assert!(
        out.status.success() && said.contains("1 passed"),
        "{name} in a process of its own: {said}"
    );
    print!("{said}");
    false
}
