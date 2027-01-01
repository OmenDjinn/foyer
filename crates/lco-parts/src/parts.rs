//! What Foyer knows about each part: its name, the interface it speaks with it, and its main program. A part that a list has and
//! this table has not belongs to a later Foyer and is not shown. SPDX-License-Identifier: GPL-3.0-only

use crate::list::Section;

#[derive(Debug, PartialEq, Eq)]
pub struct Known {
    pub id: &'static str,
    pub name: &'static str,
    pub section: Section,
    /// what it is for, when no list says it
    pub summary: &'static str,
    /// the interfaces this Foyer speaks with it: the major number, and the lowest minor one that has all it needs
    pub api: &'static [(u32, u32)],
    /// the path of its main program in a version
    pub program: &'static str,
    /// our Arch package of it
    pub package: &'static str,
    /// what is off without it
    pub without: &'static str,
}

pub const RECORDER: &str = "recorder";
pub const DOWNLOADS: &str = "downloads";
pub const PRESENTMON: &str = "presentmon";
pub const SCSKILLER: &str = "scskiller";
pub const LUDUSAVI: &str = "ludusavi";
/// It comes along with Foyer, and is used only where the user has it (`Store::on`).
pub const SPOTIFY: &str = lco_spotify::ID;
pub const LUTRIS: &str = "lutris";
/// What it runs on. Foyer starts nothing of it by itself: the starter of our Lutris does.
pub const LUTRIS_BASE: &str = "lutris-base";
pub const PICTURES: &str = "pictures";
pub const CONTROLLERS: &str = "controllers";
pub const STEAMINPUT: &str = "steaminput";
/// mpv and ffmpeg: Foyer loads the one and starts the other (`lco_base::parts::video`).
pub const MPV: &str = "mpv";
pub const YT_DLP: &str = "yt-dlp";

pub const STEAM_ADDON: &str = "steam-addon";
/// Files that Foyer reads itself; it has a set of them built in.
pub const BROWSER: &str = lco_web::ID;
/// A program that Foyer starts when something is asked; the same is built into Foyer.
pub const DETAILS: &str = lco_details::ID;

/// The three themes that come with Foyer. A theme somebody else made, or a copy of one of these, is never touched.
pub const NXE: &str = "nxe";
pub const LUMEN: &str = "lumen";
pub const IRIS: &str = "iris";

/// The Theme API of this Foyer (a test holds it to the real one). It only grows within its major number, so a theme may be written
/// for this one or an older one: the other way round than with the programs above.
pub const THEME_API: (u32, u32) = (1, 64);

pub const KNOWN: [Known; 19] = [
    Known {
        id: RECORDER,
        name: "Recorder",
        section: Section::Core,
        summary: "Records your clips and screenshots.",
        // 1.0: `status`, `screenshot` and `set-paused` with `settle` and `join`
        api: &[(1, 0)],
        program: "bin/gpu-screen-recorder",
        package: "foyer-recorder",
        without: "Clips and screenshots",
    },
    Known {
        id: DOWNLOADS,
        name: "Downloader",
        section: Section::Core,
        summary: "Fetches the files of the Downloads page, the browser and Nexus Mods.",
        // 1.0: the calls and the options that `lco_services::downloads` makes of aria2 1.37, and its notes beside a file
        // 2.0: the same calls of aria2-next, which keeps what is there in `state-dir` and gives a file its full length at once.
        // A Foyer that knows only 1.0 would take a half done file of it for a whole one
        api: &[(1, 0), (2, 0)],
        program: "bin/aria2c",
        package: "foyer-aria2",
        without: "Downloads inside Foyer",
    },
    // (before Lutris, which needs it: they are put in in this order)
    Known {
        id: LUTRIS_BASE,
        name: "Lutris base",
        section: Section::Core,
        summary: "The Python, the windows and the web pages for signing in that Lutris runs on, so that it needs nothing of your system.",
        // 1.0: `bin/python3` 3.12 with the modules Lutris imports, GTK 3, WebKit 4.1, `own_base` and the folder `tools`
        api: &[(1, 0)],
        program: "bin/python3",
        // (no package of its own: a distribution has all of it)
        package: "foyer-lutris-base",
        without: "Starting games",
    },
    Known {
        id: LUTRIS,
        name: "Lutris",
        section: Section::Core,
        summary: "Keeps your library and starts your games. Foyer's helper for the settings of a game comes with it.",
        // 1.0: `lutris:rungameid/N`, and the helper's calls and answers (`LCO1`) up to `global-apply`, in the library of the system's
        // 2.0: the same with a library, settings and a name on the bus of its own (`lco_base::parts::own_lutris`). A Foyer that knows
        // only 1.0 would look for the games in the other library
        api: &[(2, 0)],
        program: "bin/lutris",
        package: "foyer-lutris",
        without: "Starting games",
    },
    Known {
        id: PICTURES,
        name: "Game pictures",
        section: Section::Core,
        summary: "Finds covers, wide pictures and logos for your games at SteamGridDB.",
        // 1.0: the kinds hero, logo, cover, wide, square and choose, and the pictures of a look
        api: &[(1, 0)],
        program: "bin/lutris-steamgrid-heroes",
        package: "foyer-steamgrid",
        without: "New pictures for your games",
    },
    Known {
        id: CONTROLLERS,
        name: "Controllers",
        section: Section::Core,
        summary: "The service for button layouts, action sets, gyro and calibration (InputPlumber).",
        // 1.0: what the console asks of it on the system bus (`lco_input`), with the features of its `LcoFeatures`
        api: &[(1, 0)],
        program: "bin/inputplumber",
        package: "foyer-inputplumber",
        without: "Button layouts, gyro and calibration",
    },
    Known {
        id: STEAMINPUT,
        name: "Steam Input fix",
        section: Section::Core,
        summary: "Gives your controller to games that take one only from Steam, such as Monster Hunter Wilds. Its switch is in Settings: Controllers, Controller settings, Advanced settings.",
        // 1.0: `apply` for the timer, `scan` and `version`
        api: &[(1, 0)],
        program: "bin/steaminput-shim",
        package: "foyer-steaminput",
        without: "Controllers in games that listen only to Steam",
    },
    Known {
        id: MPV,
        name: "mpv",
        section: Section::Core,
        summary: "Plays your clips, and cuts trailers, clips and music for games (mpv and ffmpeg).",
        // 1.0: `lib/libmpv.so.2` with the calls of client API 2, and `bin/ffmpeg` and `bin/ffprobe` with what Foyer asks of them
        api: &[(1, 0)],
        // a small program that loads all of it and says the version: Foyer itself uses the library
        program: "bin/foyer-mpv",
        // (no package of its own: a distribution has mpv and ffmpeg)
        package: "foyer-mpv",
        without: "Clips, trailers and the music of games",
    },
    // (after the Python it runs on)
    Known {
        id: YT_DLP,
        name: "yt-dlp",
        section: Section::Core,
        summary: "Fetches trailers and theme music of games from YouTube. It needs a new version whenever YouTube changes something.",
        // 1.0: the options of `lco_details` for YouTube, `--download-sections` and `--ffmpeg-location`
        api: &[(1, 0)],
        program: "bin/yt-dlp",
        // (no package of its own: a distribution has one)
        package: "foyer-yt-dlp",
        without: "Trailers and theme music from YouTube",
    },
    Known {
        id: BROWSER,
        name: "Web browser",
        section: Section::Core,
        summary: "The add-on, the addresses and the start options of Foyer's web browser and of YouTube. Brave Origin itself is updated by your system.",
        // 1.0: the messages of `lco_core::browser::link`, and the fields of `browser.json` (`lco_web`)
        api: &[lco_web::INTERFACE],
        program: "browser/browser.json",
        // (no package of its own: a set of it is in the program)
        package: "foyer-browser",
        without: "Tabs, typing and scrolling with a controller in the web browser",
    },
    Known {
        id: DETAILS,
        name: "Game details",
        section: Section::Core,
        summary: "How Foyer reads IGDB, Steam, ProtonDB, Wikidata, the game papers, the Xbox store and YouTube. Your own IGDB keys stay in Foyer.",
        // 1.0: `lco_details::answer`, and the fields of `details.json`
        api: &[lco_details::INTERFACE],
        program: lco_details::PROGRAM,
        // (no package of its own: it is in Foyer's program)
        package: "foyer-details",
        without: "Descriptions, ratings, news, trailers and themes of games",
    },
    Known {
        id: NXE,
        name: "NXE",
        section: Section::Core,
        summary: "The look of a console dashboard of 2008.",
        // (a theme speaks `THEME_API`)
        api: &[THEME_API],
        program: "nxe/theme.toml",
        // (no package of its own: it lies with Foyer's)
        package: "foyer-theme-nxe",
        without: "This look",
    },
    Known {
        id: LUMEN,
        name: "Lumen",
        section: Section::Core,
        summary: "One row of games, their pictures all over the screen.",
        // (a theme speaks `THEME_API`)
        api: &[THEME_API],
        program: "lumen/theme.toml",
        // (no package of its own: it lies with Foyer's)
        package: "foyer-theme-lumen",
        without: "This look",
    },
    Known {
        id: IRIS,
        name: "Iris",
        section: Section::Core,
        summary: "A light look with large square pictures.",
        // (a theme speaks `THEME_API`)
        api: &[THEME_API],
        program: "iris/theme.toml",
        // (no package of its own: it lies with Foyer's)
        package: "foyer-theme-iris",
        without: "This look",
    },
    Known {
        id: PRESENTMON,
        name: "PresentMon",
        section: Section::Extension,
        summary: "Limits and measures the frame rate of a game, and shows it over the game.",
        // 1.0: `capture`, `overlay status|show|hide`, and the variables of its layer
        api: &[(1, 0)],
        program: "bin/presentmon",
        package: "foyer-presentmon",
        without: "Frame limits, frame time recordings and the readout over a game",
    },
    Known {
        id: SCSKILLER,
        name: "SCSKiller",
        section: Section::Extension,
        summary: "Prepares a game's shaders before you play, so that it stutters less the first time.",
        // 1.0: `status --json`, `game ... --json` and `queue --json` of schema 1, `game ... set`, `record`, `shared`, `cache clear`
        api: &[(1, 0)],
        program: "bin/SCSKiller-x86_64.AppImage",
        package: "foyer-scskiller",
        without: "The Shaders page and preparing shaders",
    },
    Known {
        id: LUDUSAVI,
        name: "Ludusavi",
        section: Section::Extension,
        summary: "Backs up the saves of your games, puts them back, and keeps them the same on several computers.",
        // 1.0: the commands of 0.32, `backups delete`, and the settings Foyer writes into (left out stores, smart sync)
        api: &[(1, 0)],
        // Foyer knows by this name that it is ours
        program: "bin/ludusavi-smartsync",
        package: "foyer-ludusavi",
        without: "Save backups",
    },
    Known {
        id: SPOTIFY,
        name: "Spotify",
        section: Section::Extension,
        summary: "Shows the song that plays and your playlists, and lets a controller steer it. The Spotify app itself comes from your system.",
        // 1.0: the words of `lco_spotify`
        api: &[lco_spotify::INTERFACE],
        program: lco_spotify::PROGRAM,
        // (no package of its own: it lies with Foyer's)
        package: "foyer-spotify",
        without: "The Spotify tile, its page and its card in the guide",
    },
    Known {
        id: STEAM_ADDON,
        name: "Steam add-on",
        section: Section::Extension,
        summary: "Lets Foyer talk with Steam: its questions, launch options for its games, your friends and messages.",
        // 1.0: `state.json` and `answer.json` with `v` 1, the asks and orders of `docs/steam-friends.md`, and what it hands the
        // start program `lco-steam-env`
        api: &[(1, 0)],
        program: "plugin/.millennium/Dist/index.js",
        // (no package of its own: it lies with Foyer's)
        package: "foyer-steam-addon",
        without: "Launch options for Steam games, Steam's questions inside Foyer, and Steam friends",
    },
];

/// The arguments that make a program take commands. SCSKiller's image opens its window without them.
pub fn commands(k: &Known, program: &std::path::Path) -> &'static [&'static str] {
    let image = program
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("appimage"));
    match k.id {
        SCSKILLER if image => &["--cli"],
        _ => &[],
    }
}

/// Ours stands beside what the system has: another library, other settings. So nothing that lies outside takes its place.
pub fn beside(k: &Known) -> bool {
    with_lutris(k.id)
}

/// Lutris and what it runs on: nothing of them is changed while it or a game of it runs.
pub fn with_lutris(id: &str) -> bool {
    matches!(id, LUTRIS | LUTRIS_BASE)
}

/// Its main program is a small script that is the same in many versions: its checksum does not say which one it is.
pub fn is_script(k: &Known) -> bool {
    matches!(k.id, LUTRIS | PICTURES | STEAMINPUT | YT_DLP)
}

/// It is no program of its own: another one reads it.
pub fn is_addon(k: &Known) -> bool {
    k.id == STEAM_ADDON
}

pub fn is_theme(k: &Known) -> bool {
    matches!(k.id, NXE | LUMEN | IRIS)
}

pub fn known(id: &str) -> Option<&'static Known> {
    KNOWN.iter().find(|k| k.id == id)
}
