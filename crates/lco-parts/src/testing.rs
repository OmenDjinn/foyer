//! A pretend PC and a pretend project that publishes parts, signed with a key of its own.

use crate::fits::Facts;
use crate::job::{self, From, Step};
use crate::list::{Key, LIST, List, SHIPPED, new_key, sign};
use crate::make::{Sheet, add, release, shipped};
use crate::parts::{
    BROWSER, CONTROLLERS, DETAILS, DOWNLOADS, IRIS, Known, LUDUSAVI, LUMEN, LUTRIS, LUTRIS_BASE,
    MPV, NXE, PICTURES, PRESENTMON, RECORDER, SCSKILLER, SPOTIFY, STEAM_ADDON, STEAMINPUT, YT_DLP,
    is_theme, known,
};
use crate::store::{Dirs, Store};
use lco_update::fetch::{Net, Trouble};
use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

pub struct Pc {
    pub t: tempfile::TempDir,
    pub dirs: Dirs,
    pub foyer: String,
    secret: Vec<u8>,
    pub public: Key,
}

pub fn put(p: &Path, text: &str, run: bool) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
    let mode = if run { 0o755 } else { 0o644 };
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode)).unwrap();
}

/// A program that answers as the real one does. `n`: tells builds apart.
pub fn program(id: &str, version: &str, n: &str) -> String {
    let v = crate::upstream(version);
    match id {
        RECORDER => format!("#!/bin/sh\n# set-paused settle {n}\necho {v}\n"),
        DOWNLOADS => format!(
            "#!/bin/sh\n# aria2.addUri aria2.tellStatus rpc-secret {n}\necho aria2 version {v}\necho more\n"
        ),
        CONTROLLERS => format!(
            "#!/bin/sh\n# LcoFeatures SetGyroGate StickCalibration {n}\necho inputplumber {v}\n"
        ),
        // (as 0.1.1 does: "remove --all" with no game to take it out of is an error)
        STEAMINPUT => format!(
            "#!/bin/sh\n# {n}\nd=$(realpath \"$(dirname \"$0\")/..\")\n\
             case $1 in\nversion) echo \"steaminput-shim {v}; dll: $d/share/version.dll\";;\nscan) echo no game;;\n\
             status) [ -e \"$0.game\" ] && echo a game || echo not installed in any game;;\n\
             remove) [ -e \"$0.game\" ] && [ ! -e \"$0.busy\" ] && rm \"$0.game\";;\n*) exit 1;;\nesac\n"
        ),
        STEAM_ADDON => format!("// {n}: ShowEula ShowLaunchOption\n"),
        BROWSER => {
            let t = include_str!("../../lco-web/browser/browser.json");
            let was = &lco_web::Set::built_in().sheet.version;
            t.replacen(&format!("\"{was}\""), &format!("\"{v}\""), 1)
        }
        DETAILS | SPOTIFY => format!(
            "#!/bin/sh\n# {n}\necho '{{\"hello\":{{\"interface\":\"1.0\",\"version\":\"{v}\"}}}}'\ncat >/dev/null\n"
        ),
        NXE | LUMEN | IRIS => format!(
            "# {n}\nid = \"{id}\"\nversion = \"{v}\"\napi = \"1.63\"\nentry = \"theme.slint\"\n"
        ),
        LUTRIS_BASE => format!("#!/bin/sh\n# {n}\necho lutris-base {version}\n"),
        LUTRIS => format!("#!/bin/sh\n# {n}\necho a warning\necho lutris-{v}\n"),
        MPV => format!("#!/bin/sh\n# {n}\necho mpv v{v}\necho ffmpeg 9.0.3\n"),
        YT_DLP => format!("#!/bin/sh\n# {n}\necho {v}\n"),
        PICTURES => format!("#!/bin/sh\n# {n}\necho '--kind --originals --squares'\n"),
        // (one of a later major version writes settings that an older one cannot read)
        LUDUSAVI => format!(
            "#!/bin/sh\n# ludusavi-smart-sync- {n}\ncase $1 in\nconfig) ! grep -q \"newer than {v}\" \"$0.config\";;\n\
             *) echo ludusavi {v};;\nesac\n"
        ),
        // (it writes down what it was asked, for the tests of its removal)
        SCSKILLER => format!(
            "#!/bin/sh\n# {n}\n[ \"$1\" = --cli ] && shift\ncase $1 in\n--version) echo {v};;\n\
             --help) echo 'status --json (schema 1)  game <game> --json';;\n\
             *) echo \"$*\" >>\"$0.asked\"; [ ! -e \"$0.busy\" ];;\nesac\n"
        ),
        _ => format!("#!/bin/sh\n# {n}\necho presentmon-linux {v}\n"),
    }
}

/// Foyer's helper beside a Lutris: it says which one it uses.
const HELPER: &str = r#"import json, os, sys
json.load(sys.stdin)
tree = os.path.dirname(os.path.dirname(os.path.realpath(__file__)))
print("LCO1 " + json.dumps({"ok": True, "lutris_from": os.path.join(tree, "lib/lutris/lutris")}))
"#;

/// The module that says the version of the picture program.
pub fn pictures(version: &str) -> String {
    format!("__version__ = \"{}\"\n", crate::upstream(version))
}

pub fn k(id: &str) -> &'static Known {
    known(id).unwrap()
}

impl Pc {
    pub fn new() -> Pc {
        let t = tempfile::tempdir().unwrap();
        let at = |p: &str| t.path().join(p);
        let dirs = Dirs {
            data: at("data"),
            config: at("config"),
            state: at("state"),
            home: at("home"),
            system: at("system"),
            shipped: Some(at("shipped")),
            path: vec![at("system/usr/bin")],
            libs: vec![at("home/.local/lib/lutris-console")],
            themes: vec![at("data/lutris-console/shipped-themes")],
        };
        for d in [
            &dirs.data,
            &dirs.home,
            &dirs.system,
            &at("shipped"),
            &at("web"),
        ] {
            std::fs::create_dir_all(d).unwrap();
        }
        let (secret, public) = new_key().unwrap();
        Pc {
            t,
            dirs,
            foyer: "0.3.0".into(),
            secret,
            public,
        }
    }

    pub fn at(&self, p: &str) -> PathBuf {
        self.t.path().join(p)
    }

    pub fn facts(&self) -> Facts {
        Facts {
            glibc: "2.43".into(),
            ..Facts::gather(&self.foyer, &self.dirs.system)
        }
    }

    pub fn from(&self) -> From {
        From {
            source: lco_update::fetch::Source::Folder(self.at("web")),
            name: LIST,
            keys: vec![self.public],
        }
    }

    /// Start anew, as Foyer does: what is not on the disk is forgotten.
    pub fn start(&self) -> Store {
        let mut s = Store::open(self.dirs.clone(), &[self.public]);
        s.settle(&self.facts());
        // from now on somebody is there who gives the password
        s.ask = true;
        s
    }

    /// Our package of the controller service is installed and runs: a systemd and a bus that know no more than it takes. The file
    /// `bad` has the versions that do not answer.
    pub fn service(&self, version: &str) {
        let d = &self.dirs.system;
        std::fs::create_dir_all(
            d.join(format!("var/lib/pacman/local/foyer-inputplumber-{version}")),
        )
        .unwrap();
        put(
            &d.join("usr/bin/inputplumber"),
            &program(CONTROLLERS, version, "the package"),
            true,
        );
        put(
            &d.join("usr/lib/systemd/system/inputplumber.service"),
            "[Unit]\nDescription=x\n[Service]\nExecStart=/usr/bin/inputplumber\n",
            false,
        );
        self.systemd();
        put(&d.join("answers"), crate::upstream(version), false);
    }

    /// A systemd and a bus that know no more than the tests need, and no service yet.
    pub fn systemd(&self) {
        let d = &self.dirs.system;
        let at = d.display();
        put(
            &d.join("usr/bin/systemctl"),
            &format!(
                "#!/bin/sh\necho \"$*\" >>{at}/asked\ncase $1 in\nis-active) [ -e {at}/answers ] && [ ! -e {at}/stopped ]; exit;;\n\
                 is-enabled) [ -e {at}/enabled ]; exit;;\nenable) touch {at}/enabled;;\ndisable) rm -f {at}/enabled {at}/answers;;\nesac\n\
                 case \"$1 $2\" in\nrestart*|'enable --now')\n\
                 p=$(cat {at}/usr/lib/systemd/system/inputplumber.service {at}/etc/systemd/system/inputplumber.service {at}/etc/systemd/system/inputplumber.service.d/*.conf 2>/dev/null | sed -n 's/^ExecStart=//p' | tail -n 1)\n\
                 v=$({at}$p --version | cut -d' ' -f2)\ngrep -qx \"$v\" {at}/bad 2>/dev/null && v=none\necho \"$v\" >{at}/answers;;\nesac\n"
            ),
            true,
        );
        put(
            &d.join("usr/bin/busctl"),
            &format!("#!/bin/sh\necho \"s \\\"$(cat {at}/answers)\\\"\"\n"),
            true,
        );
    }
    /// Steam is on this PC, with Millennium, which has these add-ons switched on.
    pub fn steam(&self, on: &[&str]) {
        let d = &self.dirs.system;
        put(
            &d.join("usr/bin/steam"),
            &format!("#!/bin/sh\nrm -r {}/proc/77\n", d.display()),
            true,
        );
        put(&d.join("usr/lib/millennium/libmillennium_x64.so"), "", true);
        let v = serde_json::json!({"general": {"z": 1, "a": 2}, "plugins": {"enabledPlugins": on}});
        put(
            &self.dirs.config.join("millennium/config.json"),
            &v.to_string(),
            false,
        );
    }
    pub fn steam_runs(&self) {
        // SAFETY: a plain system call
        let uid = unsafe { libc::getuid() };
        let p = self.dirs.system.join("proc/77");
        put(&p.join("comm"), "steam\n", false);
        put(
            &p.join("status"),
            &format!("State:\tS\nUid:\t{uid}\t0\n"),
            false,
        );
    }
    /// The version of the add-on that Steam would read now, when it is switched on.
    pub fn in_steam(&self) -> Option<String> {
        let at = crate::steam::place(&self.dirs);
        let t = std::fs::read_to_string(at.join("backend/main.lua")).ok()?;
        crate::steam::enabled(&self.dirs).then(|| {
            t.trim_start_matches("-- ")
                .split(':')
                .next()
                .unwrap()
                .into()
        })
    }

    /// The version that answers on the bus.
    pub fn answers(&self) -> String {
        let t = std::fs::read_to_string(self.dirs.system.join("answers")).unwrap();
        t.trim().to_string()
    }

    pub fn sheet(id: &str, version: &str) -> Sheet {
        let k = k(id);
        serde_json::from_value(serde_json::json!({
            "id": id, "name": k.name, "section": k.section, "summary": k.summary, "licence": "GPL-3.0-only",
            "version": version, "based_on": "original", "source": "", "notes": format!("What {version} brings"),
            "needs": { "foyer": "0.3.0", "api": match id { _ if is_theme(k) => "theme 1.63".into(), LUTRIS => "lutris 2.0".into(), _ => format!("{id} 1.0") } }
        }))
        .unwrap()
    }

    pub fn tree(&self, id: &str, version: &str) -> PathBuf {
        let d = self.at(&format!("build/{id}-{version}"));
        put(&d.join(k(id).program), &program(id, version, version), true);
        if id == PRESENTMON {
            put(
                &d.join("lib/libVkLayer_presentmon.so"),
                &format!("layer {version}"),
                true,
            );
            put(
                &d.join("share/vulkan/implicit_layer.d/VkLayer_presentmon.json"),
                &format!(
                    r#"{{"layer":{{"name":"x","library_path":"/usr/lib/x.so","implementation_version":"{version}"}}}}"#
                ),
                false,
            );
        }
        if id == LUTRIS {
            put(
                &d.join("lib/lutris/lutris/__init__.py"),
                &format!("# {version}\n"),
                false,
            );
            put(&d.join("helper/lco_lutris_helper.py"), HELPER, true);
        }
        if id == CONTROLLERS {
            put(&d.join("service.conf"), "Restart=on-failure\n", false);
            if crate::vercmp(version, crate::root::ALONE).is_ge() {
                let unit = "etc/systemd/system/inputplumber.service";
                for (f, t) in [
                    (
                        unit,
                        "[Service]\nExecStart=/usr/bin/inputplumber\n".to_string(),
                    ),
                    ("etc/udev/rules.d/60-pads.rules", format!("# {version}\n")),
                    (
                        "etc/polkit-1/actions/ip.policy",
                        format!("<!-- {version} -->\n"),
                    ),
                    (
                        &format!("etc/udev/hwdb.d/{version}.hwdb"),
                        "only here\n".into(),
                    ),
                ] {
                    put(&d.join("system").join(f), &t, false);
                }
            }
            put(
                &d.join("share/inputplumber/devices/60-pad.yaml"),
                &format!("# {version}\n"),
                false,
            );
        }
        if id == RECORDER {
            put(
                &d.join("system/gsr-kms-server"),
                &format!("helper {version}"),
                true,
            );
            let f = "system/foyer-recorder-nvidia.conf";
            put(&d.join(f), "options nvidia X=1\n", false);
        }
        if id == STEAM_ADDON {
            let v = crate::upstream(version);
            put(
                &d.join("plugin/plugin.json"),
                &format!(r#"{{"name":"lutris-console","version":"{v}"}}"#),
                false,
            );
            put(
                &d.join("plugin/backend/main.lua"),
                &format!("-- {version}: answer.json originals.json\n"),
                false,
            );
        }
        if id == BROWSER {
            for (n, t) in &lco_web::Set::built_in().addon {
                put(&d.join("browser/ext").join(n), t, false);
            }
        }
        if id == DETAILS {
            let t = include_str!("../../lco-details/details.json");
            let was = &lco_details::Set::built_in().version;
            let v = version.split('-').next().unwrap_or(version);
            let t = t.replacen(&format!("\"{was}\""), &format!("\"{v}\""), 1);
            put(&d.join(lco_details::SHEET), &t, false);
        }
        if is_theme(k(id)) {
            let text = format!("// {version}\n");
            put(&d.join(id).join("theme.slint"), &text, false);
            put(&d.join(id).join("components/look.slint"), &text, false);
        }
        let beside: &[&str] = match id {
            MPV => &["ffmpeg", "ffprobe"],
            YT_DLP => &["qjs"],
            _ => &[],
        };
        for b in beside {
            put(&d.join("bin").join(b), "#!/bin/sh\nexit 0\n", true);
        }
        if id == PICTURES {
            put(
                &d.join("lutris_steamgrid/__init__.py"),
                &pictures(version),
                false,
            );
        }
        if id == LUDUSAVI {
            put(
                &d.join("share/applications/org.lutrisconsole.Ludusavi.desktop"),
                "[Desktop Entry]\nName=Ludusavi Smart Sync\nExec=ludusavi-smartsync gui\nIcon=org.lutrisconsole.Ludusavi\n",
                false,
            );
        }
        d
    }

    fn plain(&self) -> Option<List> {
        let t = std::fs::read(self.at("web/plain.json")).ok()?;
        Some(List::parse(&t).unwrap())
    }

    /// Change the list and sign it again.
    pub fn list(&self, f: impl FnOnce(&mut List)) {
        let mut l = self.plain().unwrap();
        f(&mut l);
        self.publish_list(&l);
    }

    pub fn publish_list(&self, l: &List) {
        let t = serde_json::to_vec(l).unwrap();
        std::fs::write(self.at("web/plain.json"), &t).unwrap();
        std::fs::write(self.at("web").join(LIST), sign(&t, &self.secret).unwrap()).unwrap();
    }

    pub fn publish(&self, id: &str, version: &str) {
        self.publish_with(id, version, |_| {});
    }

    pub fn publish_with(&self, id: &str, version: &str, f: impl FnOnce(&mut Sheet)) {
        let mut s = Pc::sheet(id, version);
        f(&mut s);
        self.publish_sheet(&s, &self.tree(id, version));
    }

    /// One whose files the test has changed.
    pub fn publish_tree(&self, id: &str, version: &str, tree: &Path) {
        self.publish_sheet(&Pc::sheet(id, version), tree);
    }

    fn publish_sheet(&self, s: &Sheet, tree: &Path) {
        let (p, _) = release(s, &[tree.to_path_buf()], &self.at("web"), "", 1).unwrap();
        self.publish_list(&add(self.plain(), &s.id, p, 1, false).unwrap());
    }

    /// Foyer brings this version of a theme.
    pub fn ships_theme(&self, id: &str, version: &str) {
        let at = self.dirs.themes[0].join(id);
        put(
            &at.join("theme.toml"),
            &program(id, version, "shipped"),
            false,
        );
        put(&at.join("theme.slint"), "// shipped\n", false);
        put(&at.join("components/look.slint"), "// shipped\n", false);
    }

    /// Foyer brings this version of the recorder.
    pub fn ship(&self, version: &str) {
        self.ships(RECORDER, version, version);
    }

    /// Foyer brings this version of a core part. `n`: tells builds apart.
    pub fn ships(&self, id: &str, version: &str, n: &str) {
        let at = match id {
            RECORDER => "gsr/gpu-screen-recorder",
            _ => "aria2c/aria2c",
        };
        let f = self.dirs.libs[0].join(at);
        put(&f, &program(id, version, n), true);
        let p = shipped(&Pc::sheet(id, version), &f).unwrap();
        let list = self.at("shipped").join(SHIPPED);
        let have = std::fs::read(&list).ok().map(|t| List::parse(&t).unwrap());
        let l = add(have, id, p, 1, true).unwrap();
        std::fs::write(list, serde_json::to_vec(&l).unwrap()).unwrap();
    }

    /// The file of this Foyer has this version packed in it, as its AppImage does.
    pub fn packs(&self, id: &str, version: &str) {
        self.packs_with(id, version, |_| {});
    }

    pub fn packs_with(&self, id: &str, version: &str, f: impl FnOnce(&mut Sheet)) {
        let at = self.at("shipped");
        let tree = self.tree(id, version);
        let mut sheet = Pc::sheet(id, version);
        f(&mut sheet);
        let (p, _) = release(&sheet, &[tree], &at, "", 1).unwrap();
        let list = at.join(SHIPPED);
        let have = std::fs::read(&list).ok().map(|t| List::parse(&t).unwrap());
        let l = add(have, id, p, 1, true).unwrap();
        std::fs::write(list, serde_json::to_vec(&l).unwrap()).unwrap();
    }

    pub fn look(&self, s: &mut Store) -> Result<(), Trouble> {
        job::look(s, &Net::quick(), &self.from())
    }

    /// Fetch this version, as a press of the button does.
    pub fn get(&self, s: &mut Store, id: &str, version: &str) -> Result<(), Trouble> {
        let r = s.release(id, version).unwrap().clone();
        let stop = AtomicBool::new(false);
        let mut steps: Vec<Step> = vec![];
        job::get(
            s,
            &Net::quick(),
            &self.from(),
            k(id),
            &r,
            &self.facts(),
            &stop,
            &mut |x| steps.push(x),
        )
    }

    /// Look, and take the newest that is offered.
    pub fn update(&self, s: &mut Store, id: &str) -> String {
        self.look(s).unwrap();
        let v = s.offer(k(id), &self.facts()).fits.unwrap().version;
        self.get(s, id, &v).unwrap();
        v
    }

    /// What a program that asks the way Foyer does gets, and what it says.
    pub fn runs(&self, s: &Store, id: &str) -> Option<String> {
        let link = self.dirs.part(id).join("current/tree").join(k(id).program);
        let p = if link.exists() {
            link
        } else {
            s.outside(k(id))?.path
        };
        let mut c = std::process::Command::new(p);
        let o = c.arg("--version").output().unwrap();
        Some(String::from_utf8(o.stdout).unwrap().trim().to_string())
    }

    /// Every file below a folder with its text: two of these are equal when nothing was touched.
    pub fn files(&self, dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
        let mut out = BTreeMap::new();
        let mut dirs = vec![dir.to_path_buf()];
        while let Some(d) = dirs.pop() {
            for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                let p = e.path();
                match std::fs::read_link(&p) {
                    Ok(l) => {
                        out.insert(p, l.to_string_lossy().into_owned().into_bytes());
                    }
                    Err(_) if p.is_dir() => dirs.push(p),
                    Err(_) => {
                        out.insert(p.clone(), std::fs::read(p).unwrap());
                    }
                }
            }
        }
        out
    }
}
