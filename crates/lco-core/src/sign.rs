//! The signs of the panels (`ChannelItem.sign`) and of the pages of Settings (`Form.page-glyphs`), 1.21.
//!
//! A sign is a word, never a picture: the theme looks it up and draws its own art. For a games source or a runner the word
//! is its neutral class (`store`, `wine`, `native`, `pc`, `emulator`, `pointer`, `arcade`, `web`, `disc`, `portable`,
//! `floppy`, `generic`); no store or maker has its mark here. For every other panel the words are the art names of the NXE
//! theme (`library`, `play-last`, `all-games` ...): the list is open and a theme draws what it knows. One table, so every
//! theme gets the same sign for the same panel.

/// A rule matches an id that equals one of its names or ends with ":<name>"; a name led by "=" matches the plain id only.
type Rules = &'static [(&'static [&'static str], &'static str)];

pub(crate) const SOURCE_RULES: &[(&[&str], &str)] = &[
    (
        &[
            "steam",
            "steamwindows",
            "steamfamily",
            "gog",
            "egs",
            "epic",
            "humblebundle",
            "itchio",
            "amazon",
            "ubisoft",
            "ea_app",
            "origin",
            "battlenet",
            "zoomplatform",
            "zoom",
            "flathub",
        ],
        "store",
    ),
    (&["wine", "proton", "umu", "winesteam"], "wine"),
    (&["linux", "native", "steamlinux", "xdg"], "native"),
    (&["lutris", "local", "pc", "86box", "pcem"], "pc"),
    (
        &[
            "dosbox",
            "atari800",
            "fsuae",
            "hatari",
            "vice",
            "basiliskii",
            "microm8",
            "minivmac",
            "sheepshaver",
            "speccy",
            "openmsx",
        ],
        "floppy",
    ),
    (&["scummvm", "ags"], "pointer"),
    (
        &[
            "dolphin",
            "cemu",
            "duckstation",
            "pcsx2",
            "redream",
            "reicast",
            "rpcs3",
            "shadps4",
            "xemu",
            "xenia",
        ],
        "disc",
    ),
    (
        &[
            "azahar", "ryujinx", "vita3k", "yuzu", "citra", "desmume", "melonds", "mgba", "ppsspp",
        ],
        "portable",
    ),
    (&["mame", "supermodel"], "arcade"),
    (&["web", "browser", "ruffle"], "web"),
    (
        &[
            "libretro",
            "retroarch",
            "jzintv",
            "mednafen",
            "mupen64plus",
            "o2em",
            "osmose",
            "snes9x",
            "colem",
            "dgen",
            "rosaliesmupengui",
            "stella",
            "virtualjaguar",
            "easyrpg",
            "pico8",
            "tic80",
            "emulator",
        ],
        "emulator",
    ),
    (&["flatpak", "zdoom", "frotz"], "generic"),
];
pub(crate) const ITEM_RULES: &[(&[&str], &str)] = &[
    (&["library", "games"], "library"),
    (&["all", "more-games"], "all-games"),
    (&["recent", "running", "last-played"], "recent"),
    (&["favourites", "favorites"], "favourites"),
    (&["categories", "organizer", "rules"], "categories"),
    (&["sources"], "sources"),
    (&["spotify", "=music"], "music"),
    (&["search"], "search"),
    (&["themes", "theme-picker", "theme-builder"], "themes"),
    (&["settings", "preferences"], "settings"),
    (&["power", "shutdown", "poweroff"], "power"),
    (&["extensions", "plugins", "panel"], "extensions"),
    (&["hidden"], "hidden"),
    (&["presentmon"], "presentmon"),
    (&["shaders"], "shaders"),
    (&["gallery"], "captures"),
    // 1.54
    (&["saves"], "saves"),
    // 1.60
    (&["friends"], "friends"),
    (&["downloads"], "download"),
    (&["profile"], "profile"),
    (&["figures", "figure", "first", "avatar"], "figure"),
    (&["editor"], "figure-face"),
    (&["random", "new-figure"], "figure-random"),
    (&["stats"], "stats"),
    (&["achievements"], "achievements"),
    (&["discovery"], "discovery"),
    (&["reader", "news"], "reader"),
    (&["installed"], "installed"),
    (&["calendar"], "calendar"),
    (&["screenshot", "screenshots"], "screenshot"),
    (&["sound", "volume"], "sound"),
    (&["home"], "home"),
    (&["exit", "quit", "close", "desktop"], "exit"),
    (&["sleep", "suspend"], "sleep"),
    (&["restart", "reboot"], "restart"),
    (&["lock"], "lock"),
    (&["credits", "about", "help", "details"], "info"),
    (&["add", "install"], "add"),
    (&["keys", "controls"], "tip-keys"),
    (&["pad", "controller", "pause"], "pad"),
];

/// Settings pages: the id of a page of the "settings" form and the sign before it.
pub(crate) const PAGE_GLYPHS: &[(&str, &str)] = &[
    ("profile", "profile"),
    ("customization", "themes"),
    ("sound", "sound"),
    ("saves", "tip-files"),
    ("lutris", "all-games"),
    ("launch", "launch"),
    ("hidden", "hidden"),
    ("overlay", "overlay"),
    ("steam-friends", "friends"),
    ("captures", "screenshot"),
    ("downloads", "installed"),
    ("updates", "restart"),
    ("updates-foyer", "restart"),
    ("part-recorder", "screenshot"),
    ("part-downloads", "installed"),
    ("part-lutris", "launch"),
    ("part-lutris-base", "launch"),
    ("part-pictures", "game-page"),
    ("part-controllers", "pad"),
    ("part-steaminput", "pad"),
    ("part-mpv", "play-last"),
    ("part-yt-dlp", "play-last"),
    ("part-browser", "globe"),
    ("part-details", "info"),
    ("part-nxe", "themes"),
    ("part-lumen", "themes"),
    ("part-iris", "themes"),
    ("about", "info"),
    ("dashboard", "home"),
    ("game-page", "game-page"),
    ("attract", "play-last"),
    ("motion", "motion"),
    ("intro", "startup"),
    ("theme", "themes"),
    ("sound-console", "sound"),
    ("sound-music", "music"),
    ("sound-themes", "game-music"),
    ("sound-spotify", "stream"),
    ("saves-home", "restart"),
    ("saves-backup", "category"),
    ("saves-sources", "sources"),
    ("saves-games", "hidden"),
    ("saves-redirect", "stream"),
    ("saves-custom", "add"),
    ("saves-cloud", "cloud"),
    ("controllers", "pad"),
    ("controller-layouts", "pad"),
    ("controllers-buttons", "pad"),
    ("controllers-dpad", "pad"),
    ("controllers-triggers", "pad"),
    ("controllers-sticks", "pad"),
    ("pads", "pad"),
    ("pads-adv", "pad"),
    ("pads-chords", "pad"),
    ("pad-detail", "pad"),
    ("pad-test", "pad"),
    ("pad-calib", "pad"),
    ("pad-zones", "pad"),
    ("controllers-gyro", "motion"),
    ("controllers-menus", "pad"),
];

fn hit(id: &str, name: &str) -> bool {
    if let Some(plain) = name.strip_prefix('=') {
        return id == plain;
    }
    id == name
        || id
            .strip_suffix(name)
            .is_some_and(|front| front.ends_with(':'))
}

fn first(rules: Rules, id: &str) -> Option<&'static str> {
    rules
        .iter()
        .find(|(names, _)| names.iter().any(|n| hit(id, n)))
        .map(|(_, sign)| *sign)
}

/// The neutral class of a games source or runner by its Lutris id (or "<prefix>:<id>"); "generic" for one it does not know.
pub fn source_class(id: &str) -> &'static str {
    first(SOURCE_RULES, id).unwrap_or("generic")
}

/// The sign of a panel by its kind and id; "" when it has none (an unknown kind: the face with its label alone).
/// A "source" panel gets its class (see [`source_class`]); a page or an action nothing else matches gets "more".
pub fn item_sign(kind: &str, id: &str) -> String {
    let word = |w: &str| w.to_string();
    match kind {
        "last" => return word("play-last"),
        "profile" => return word("profile"),
        "more" => return word("more"),
        "figure" => return word("figure"),
        "friend" => return word("friends"),
        "source" => return word(source_class(id)),
        "game" => return word("library"),
        "app" => {
            return word(if id.ends_with(":browser") {
                "web"
            } else {
                "tv"
            });
        }
        "group" => {
            return word(if id.ends_with("sources") {
                "sources"
            } else if id.ends_with("figures") {
                "figure"
            } else {
                "categories"
            });
        }
        "category" => {
            const ENDS: &[(&str, &str)] = &[
                (":favourites", "favourites"),
                (":favorites", "favourites"),
                (":favorite", "favourites"),
                (":hidden", "hidden"),
                (":installed", "installed"),
                (":recent", "recent"),
                (":all", "all-games"),
            ];
            let found = ENDS.iter().find(|(e, _)| id.ends_with(e));
            return word(found.map_or("category", |(_, s)| s));
        }
        "tip" => {
            const ENDS: &[(&str, &str)] = &[
                ("figure", "tip-figure"),
                ("files", "tip-files"),
                ("names", "tip-names"),
                ("keys", "tip-keys"),
                ("search", "search"),
                ("saves", "cloud"),
                ("launch", "runner"),
            ];
            let found = ENDS.iter().find(|(e, _)| id.ends_with(e));
            return word(found.map_or("info", |(_, s)| s));
        }
        _ => {}
    }
    match first(ITEM_RULES, id) {
        Some(s) => word(s),
        None if kind == "page" || kind == "action" => word("more"),
        None => String::new(),
    }
}

/// `ChannelItem.sign`: a game with a source (its store, but "lutris" is no store: then its runner) gets the class of that
/// source; any other panel gets [`item_sign`].
pub fn panel_sign(kind: &str, id: &str, has_game: bool, store: &str, runner: &str) -> String {
    let source = if !store.is_empty() && store != "lutris" {
        store
    } else {
        runner
    };
    if kind == "game" && has_game && !source.is_empty() {
        source_class(source).to_string()
    } else {
        item_sign(kind, id)
    }
}

/// `Form.page-glyphs` entry: the sign before a page of the "settings" form; "" for a page with none.
pub fn page_glyph(page_id: &str) -> &'static str {
    PAGE_GLYPHS
        .iter()
        .find(|(id, _)| *id == page_id)
        .map_or("", |(_, g)| g)
}

#[cfg(test)]
#[path = "sign_tests.rs"]
mod tests;
