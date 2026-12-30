//! Pages 7 to 13: recording, PresentMon, SCSKiller, save backups, the extras, Foyer's own behaviour and the end.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use super::{Cmd, Ctx, Entry, Page, Step, quote};
use crate::facts::{Gpu, Lock, Programs};
use crate::model::*;

const SGDB_PAGE: &str = "https://www.steamgriddb.com/profile/preferences/api";
const IGDB_PAGE: &str = "https://dev.twitch.tv/console/apps";
const FLATHUB: &str = "https://dl.flathub.org/repo/flathub.flatpakrepo";
const LUDUSAVI: &str = "com.github.mtkennerly.ludusavi";

const RECORDER: &str = "/usr/lib/lutris-console/gsr/gpu-screen-recorder";
const CLIP: &str = "~/.cache/foyer-setup/test.mp4";

/// The row of a program that is there but does not start: nothing to install here.
fn broken(mut s: Step, ctx: &Ctx, lost: &str) -> Step {
    s.ready = false;
    s.why = if ctx.update_first() {
        "Install System updates, then check again.".into()
    } else {
        // updating cannot help, so say what the user is left with
        format!(
            "It does not start on this system. Foyer works without it, {lost}. A newer Foyer may bring one that starts."
        )
    };
    s.unavailable("Does not start")
}

/// The five-second test, with the codecs, container and sound of Foyer's own recorder (`lco_core::share`), and its
/// second try without Vulkan.
fn record_test(program: &str, config: &lco_core::config::Config) -> String {
    let s = lco_core::share::settings(config, None);
    let sound = lco_core::share::audio_source(s.sound, s.mic, None, None)
        .map(|a| format!(" -a '{a}'"))
        .unwrap_or_default();
    let record = |codec: &str| {
        format!(
            "timeout --preserve-status -s INT 5 {program} -w screen -f 60 -c mp4 -k {codec}{sound} -o {CLIP} && test -s {CLIP}"
        )
    };
    format!(
        "mkdir -p ~/.cache/foyer-setup && rm -f {CLIP} && {{ {} || {} || {{ rm -f {CLIP}; echo \"The test recording did not work, so Foyer could not record clips here. The lines above say why.\"; false; }}; }} && mpv {CLIP}",
        record("hevc_vulkan"),
        record("hevc"),
    )
}

fn switch(id: &str, name: &str, why: &str, on: bool) -> Entry {
    Item::Switch(SwitchView {
        id: id.into(),
        name: name.into(),
        why: why.into(),
        on,
        enabled: true,
    })
    .into()
}

pub(super) fn recording(ctx: &Ctx) -> Page {
    let f = ctx.facts;
    let p = &f.programs;
    let have = !p.recorder_broken && f.good("foyer-recorder", p.recorder);
    let recorder = Step::new(
        "record.ours",
        "Our recorder",
        "Records the game and leaves the menu out.",
        have,
    );
    let recorder = if p.recorder_broken {
        broken(recorder, ctx, "but nothing is recorded")
    } else {
        ctx.ours(recorder, "foyer-recorder")
    };
    let tools = Step::new(
        "record.tools",
        "Clip tools",
        "ffmpeg and mpv",
        f.programs.ffmpeg && f.programs.mpv,
    );
    let tools = if tools.ready {
        tools.one_line()
    } else {
        ctx.repo(tools, &["ffmpeg", "mpv"])
    };
    let mut test = Step::new(
        "record.test",
        "Record five seconds",
        "Then play it back",
        have && f.programs.recorded,
    )
    .not_in_all();
    if !test.ready {
        let program = if f.programs.recorder && f.programs.recorder_local {
            "~/.local/lib/lutris-console/gsr/gpu-screen-recorder"
        } else {
            RECORDER
        };
        test = test
            .line(record_test(program, ctx.config))
            .after(!have, "our recorder")
            .after(!f.programs.mpv, "the clip tools");
        if !have {
            test = ctx.on_arch(test);
        }
    }
    let mut list: Vec<Entry> = vec![recorder.into(), tools.into()];
    let intel = f.system.gpus.contains(&Gpu::Intel);
    // with no other card nothing is recorded without the driver
    let runs = |g: &Gpu| *g != Gpu::Nvidia || !(f.system.no_driver || f.system.driver_stopped);
    let only_intel = intel && f.system.gpus.iter().all(|g| *g == Gpu::Intel || !runs(g));
    test = test.after(only_intel && !p.intel_video, "the Intel driver");
    if intel {
        let driver = Step::new(
            "record.intel",
            "Intel video driver",
            if only_intel {
                "For Intel graphics of 2015 and newer. Older ones cannot record."
            } else {
                "Needed only when your screen hangs on the Intel chip. For Intel graphics of 2015 and newer; older ones cannot record."
            },
            p.intel_video,
        );
        let driver = if driver.ready {
            driver.one_line()
        } else {
            let driver = ctx.repo(driver, &["intel-media-driver"]);
            if only_intel {
                driver.word("Needed to record")
            } else {
                driver.not_in_all()
            }
        };
        list.push(driver.into());
    }
    list.push(test.into());
    let set = ctx.config.share_recording;
    // a longer ring than Foyer's own five minutes goes to the disk, as Foyer does it
    let minutes = lco_core::share::keep_minutes(ctx.config.share_keep_minutes);
    let title = match minutes {
        1 => "Always keep the last minute".to_owned(),
        n => format!("Always keep the last {n} minutes"),
    };
    let cost = if ctx.config.share_ring == "disk" || minutes > 5 {
        "Writes about 9 GB to the disk for each hour of play."
    } else {
        "Uses up to about 1 GB of memory."
    };
    // without a recorder the switch would promise something
    let cannot = !have && (!f.system.arch || p.recorder_broken);
    let why = if cannot {
        "There is no recorder here, so nothing can be kept.".to_owned()
    } else {
        format!("Lets you save something that just happened. {cost}")
    };
    let keep = Item::Switch(SwitchView {
        id: "record".into(),
        name: title,
        why,
        on: !cannot && ctx.on("record", set),
        enabled: !cannot,
    })
    .into();
    let mut page = Page::titled("Recording", "Save clips and screenshots of your games.")
        .note(
            "Why ours",
            "It pauses while the overlay is open, so clips do not show it.",
        )
        .note(
            "Be aware",
            "A clip can catch your desktop when you switch windows.",
        )
        .note("If you skip it", "No clips or Share tab in Foyer.")
        .block(None, {
            list.push(keep);
            list
        });
    page.kicker = ", optional";
    page.skip_text = Some("Foyer will not record anything.");
    page
}

pub(super) fn presentmon(ctx: &Ctx) -> Page {
    let f = ctx.facts;
    let p = &f.programs;
    // the package of that name is another version, without the limits Foyer sets
    let other = f.has("presentmon-linux");
    let have = !p.presentmon_broken
        && f.good("foyer-presentmon", p.presentmon && !other)
        && p.presentmon_layer;
    let mut ours = Step::new(
        "pm.ours",
        "Our PresentMon",
        "The measuring part and its window.",
        have,
    );
    if p.presentmon_broken {
        ours = broken(ours, ctx, "but frame times and limits are hidden");
    } else if !have {
        ours = ctx.ours(ours, "foyer-presentmon");
        if other {
            ours.why
                .push_str(" If pacman asks to remove presentmon-linux, answer y.");
        }
    }
    let games = if ctx.notes.skips(PageId::SteamAddon) {
        let mut s = Step::new("pm.steam", "Steam games", "Need the Steam add-on", false).one_line();
        s.skipped = Some("Add-on skipped".into());
        s
    } else if f.addon.answers || (f.addon.files && f.addon.enabled) {
        // it only answers while Steam runs, so being set up is enough here
        Step::new(
            "pm.steam",
            "Steam games",
            "Reached through the Steam add-on",
            true,
        )
        .one_line()
    } else {
        Step::new("pm.steam", "Steam games", "Need the Steam add-on", false)
            .after(true, "the add-on")
            .one_line()
    }
    .not_in_all();
    let mut test = Step::new(
        "pm.test",
        "Measure a test window",
        "Checks that numbers arrive",
        have && p.measured,
    )
    .not_in_all();
    if !test.ready {
        test = test
            .line(
                "mkdir -p ~/.cache/foyer-setup && rm -f ~/.cache/foyer-setup/presentmon.csv && { PRESENTMON_LAYER=1 timeout 9 vkcube >/dev/null 2>&1 & sleep 2; presentmon capture --process_name vkcube --timed 5 --terminate_after_timed --terminate_on_proc_exit --no_console_stats --output_file ~/.cache/foyer-setup/presentmon.csv; test \"$(wc -l < ~/.cache/foyer-setup/presentmon.csv)\" -gt 1; }"
            )
            .after(!have, "PresentMon")
            .after(!p.vkcube, "vulkan-tools");
        if !p.vkcube && !f.system.arch {
            test = test.unavailable("Needs vkcube");
        }
        if !have {
            test = ctx.on_arch(test);
        }
    }
    let mut list: Vec<Entry> = vec![ours.into(), games.into()];
    if !p.vkcube && f.system.arch {
        let tools = Step::new("pm.tools", "vulkan-tools", "Draws the test window", false);
        list.push(ctx.repo(tools, &["vulkan-tools"]).not_in_all().into());
    }
    list.push(test.into());
    let mut page = Page::titled(
        "PresentMon",
        "Shows how smooth a game really is: frame times, stutter, frame limits and saved sessions.",
    )
    .note(
        "Why ours",
        "It is the version Foyer was tested with. Older ones lack parts that Foyer needs.",
    )
    .note(
        "What changes",
        "Adds a small measuring part that games load when they start. No game files are changed.",
    )
    .note(
        "If you skip it",
        "The PresentMon page and frame limits are hidden.",
    )
    .block(None, list);
    page.kicker = ", optional";
    page.skip_text = Some("Frame times and limits stay hidden.");
    page
}

pub(super) fn scskiller(ctx: &Ctx) -> Page {
    let f = ctx.facts;
    let k = &f.scsk;
    let fuse = Step::new("scsk.fuse", "fuse3", "Needed to start SCSKiller", k.fuse3);
    let fuse = if fuse.ready {
        fuse.one_line()
    } else {
        ctx.repo(fuse, &["fuse3"])
    };
    let same = k.found.is_some() && (k.image_size.is_none() || k.size == k.image_size);
    let own = f.home.join(".local/bin/SCSKiller-x86_64.AppImage");
    // Foyer takes a `scskiller` on PATH before any copy we could put there
    let apps = f.home.join("Applications");
    let first = k
        .found
        .as_deref()
        .filter(|p| *p != own && !p.starts_with(&apps));
    let why = match &k.found {
        _ if same => "The copy made for Foyer.",
        Some(p) if *p == own => {
            "Pressing Run keeps your copy as SCSKiller-x86_64.AppImage.before-foyer and puts ours in its place."
        }
        Some(_) => "Your copy stays where it is. Ours goes to ~/.local/bin.",
        None => "Puts the copy made for Foyer in ~/.local/bin.",
    };
    let mut ours = Step::new("scsk.ours", "Our SCSKiller", why, same);
    if !same {
        let source = f
            .scskiller_image
            .as_deref()
            .and_then(|p| quote(p.to_str()?));
        match (source, first) {
            (None, _) => ours = ours.unavailable("Not in this version"),
            (Some(_), Some(other)) => {
                ours.why = format!("{} is used first. Remove it to use ours.", other.display());
                ours = ours.not_in_all().unavailable("Another copy");
            }
            (Some(source), None) => {
                let to = "~/.local/bin/SCSKiller-x86_64.AppImage";
                let install = format!("install -Dm755 {source} {to}");
                ours = if k.found.is_some() {
                    // an older kept copy is numbered, not written over
                    ours.not_in_all().word("Another copy").line(format!(
                        "test ! -e {to} || mv --backup=numbered {to} {to}.before-foyer && {install}"
                    ))
                } else {
                    ours.line(install)
                };
                // the source is inside the mounted image, gone once the window closes
                ours.no_copy = f.appimage.is_some();
            }
        }
    }
    let mut check = Step::new(
        "scsk.check",
        "Check that it answers",
        "A quick test",
        k.found.is_some() && k.answered,
    );
    if !check.ready {
        let program = match &k.found {
            Some(p) if p != &own => p.to_str().and_then(quote),
            _ => None,
        }
        .unwrap_or_else(|| "~/.local/bin/SCSKiller-x86_64.AppImage".into());
        check = check
            .line(format!(
                "mkdir -p ~/.cache/foyer-setup && {program} --version > ~/.cache/foyer-setup/scskiller-version.txt"
            ))
            .after(k.found.is_none(), "our SCSKiller")
            .after(!k.fuse3, "fuse3");
    }
    let mut page = Page::titled(
        "SCSKiller",
        "Prepares a game's shaders before you play, so it stutters less the first time.",
    )
    .note(
        "Why ours",
        "The normal version does not tell Foyer's Shaders page what it needs to know.",
    )
    .note(
        "Be aware",
        "It uses your processor and disk while it works, and downloads a compression library the first time.",
    )
    .note(
        "If you skip it",
        "The Shaders page is hidden, and first runs of a game may stutter more.",
    )
    .block(None, vec![fuse.into(), ours.into(), check.into()]);
    page.kicker = ", optional";
    page.skip_text = Some("First runs of a game may stutter more.");
    page
}

/// What it costs not to install our Ludusavi.
pub(super) fn without_ours(p: &Programs) -> &'static str {
    match (p.ludusavi_ours, p.ludusavi && !p.ludusavi_broken) {
        (true, _) => "Foyer goes on with the Ludusavi you have.",
        (_, true) => "Foyer goes on with the Ludusavi you have, without smart sync.",
        _ => "Your saved games are not copied.",
    }
}

/// The Ludusavi that Foyer uses for the saves of all games: our build of it, with smart sync. Where our packages cannot be installed it
/// is the one from Flathub.
pub(super) fn saves(ctx: &Ctx) -> Page {
    const OURS: &str = "foyer-ludusavi";
    let f = ctx.facts;
    let p = &f.programs;
    let lead = "Copies the saves of your games, so that you can go back to an older one.";
    let ready = match p.saves_on {
        true => "Foyer uses it for all your games.",
        false => "Switch save backups on in Foyer: Settings, Save backups.",
    };
    let have = !p.ludusavi_broken && f.good(OURS, p.ludusavi_ours);
    let mut page = Page::titled(PageId::Saves.name(), lead);
    if have || p.ludusavi_broken || f.system.arch && f.bundle.contains_key(OURS) {
        let why = "Our version of Ludusavi. rclone comes with it, which reaches your cloud.";
        let mut ours = Step::new("saves.ludusavi", "Ludusavi Smart Sync", why, have);
        if p.ludusavi_broken {
            ours = broken(ours, ctx, "but copies no saves");
        } else if have {
            ours.why = ready.into();
        } else {
            ours = ctx.ours(ours, OURS);
        }
        let mut list = vec![ours.into()];
        page = page
            .note(
                "Why ours",
                "It has smart sync: the same backups on all your PCs, through your own cloud. Foyer uses it for all your games.",
            )
            .note(
                "Your cloud",
                "Connect one in Ludusavi's own window, under Other: Google Drive, OneDrive, Dropbox and others. Smart sync is started there too. Without a cloud your backups stay on this PC.",
            );
        if p.saves_apart {
            page = page.note(
                "Where your backups are",
                "Foyer keeps them apart from Ludusavi's own, and then the cloud and smart sync do not take them. To change it in Foyer: Settings, Save backups, Where and how many, Keep them in.",
            );
        }
        // it goes on with the settings of the one that is here
        if p.ludusavi && have {
            let old = match (p.ludusavi_flathub, p.ludusavi_plain, p.saves_over) {
                (false, ..) => "Your other Ludusavi has the same settings. You can remove it.",
                (true, _, true) => {
                    "Foyer does not use the Ludusavi from Flathub any more. You can remove it."
                }
                // (its settings may go with it)
                (true, false, false) => {
                    "Start Foyer once: it takes over what you set in the Ludusavi from Flathub. After that you can remove that one."
                }
                (true, true, false) => {
                    "Start Foyer once: it goes on with the settings of your distribution's Ludusavi or, if that has none, of the one from Flathub. After that you can remove both."
                }
            };
            list.push(Item::Text(old.into()).into());
        } else if p.ludusavi {
            page = page.note(
                "The one you have",
                "Ours goes on with its settings, and your backups stay.",
            );
        }
        page = page.block(None, list);
    } else {
        let mut any = Step::new(
            "saves.ludusavi",
            "Ludusavi",
            "The normal version, from Flathub.",
            p.ludusavi,
        );
        if any.ready {
            any.why = ready.into();
        } else if !p.flatpak {
            any.why = "Flatpak comes first, then Ludusavi.".into();
            any = ctx.repo(any, &["flatpak"]);
        } else {
            any = any.line(match p.flathub {
                Some("user") => format!("flatpak install --user flathub {LUDUSAVI}"),
                Some(_) => format!("flatpak install flathub {LUDUSAVI}"),
                None => format!(
                    "flatpak remote-add --if-not-exists --user flathub {FLATHUB} && flatpak install --user flathub {LUDUSAVI}"
                ),
            });
        }
        page = page
            .note(
                "Smart sync",
                "Our own version keeps your backups the same on all your PCs. It cannot be installed here yet, but the normal Ludusavi works in Foyer too.",
            )
            .block(None, vec![any.into()]);
    }
    let cost = without_ours(p);
    if page.steps().iter().any(|s| !s.ready) {
        page = page.note("If you skip it", cost);
    }
    page.kicker = ", optional";
    page.skip_text = Some(cost);
    page
}

fn fold(id: &'static str, name: &str, why: &str, items: Vec<Entry>) -> Entry {
    Entry::Fold {
        id,
        name: name.into(),
        why: why.into(),
        items,
    }
}

fn steps(lines: &[&str]) -> Vec<Entry> {
    lines
        .iter()
        .map(|l| Item::Text((*l).into()).into())
        .collect()
}

/// The regular Brave, where it is still here as a package: Foyer used it until 0.2.2. Never part of a button for more than
/// this one.
fn old_brave(ctx: &Ctx) -> Option<Step> {
    let f = ctx.facts;
    let here: Vec<&str> = ["brave-bin", "brave-browser"]
        .into_iter()
        .filter(|p| f.has(p))
        .collect();
    if here.is_empty() {
        return None;
    }
    let why = if f.programs.own_brave {
        "Foyer does not need it any more. You use it yourself: its bookmarks stay on this PC, but Brave Origin does not show them."
    } else {
        "Foyer does not need it any more. This removes it."
    };
    let step = Step::new("x.brave-old", "The old Brave", why, false)
        .cmd(Cmd::Line {
            line: format!("sudo pacman -R {}", here.join(" ")),
            stop: false,
        })
        .not_in_all()
        .after(!f.programs.brave, "Brave Origin")
        .after(f.system.lock == Lock::Left, "the old lock");
    Some(step)
}

pub(super) fn extras(ctx: &Ctx) -> Page {
    let f = ctx.facts;
    let p = &f.programs;
    // the row already says Ready: the line under it says what to do, or what it is
    let done = |mut s: Step, why: &str| {
        if s.ready && !why.is_empty() {
            s.why = why.into();
        }
        s.not_in_all()
    };

    let spotify = Step::new(
        "x.spotify",
        "Play, pause and skip",
        "The Spotify app.",
        p.spotify,
    );
    let spotify = done(spotify, "Sign in once in the Spotify app.");
    let spotify = if spotify.ready {
        spotify
    } else {
        ctx.repo(spotify, &["spotify-launcher"])
    };

    let web = done(
        Step::new(
            "x.brave",
            "Brave Origin",
            "The only browser Foyer can use. Free on Linux.",
            p.brave,
        ),
        "",
    );
    let web = if web.ready {
        web
    } else {
        ctx.extra(web, &["brave-origin-bin"])
    };
    let mut web = vec![web.into()];
    web.extend(old_brave(ctx).map(Entry::from));

    let aria = done(
        Step::new(
            "x.aria2",
            "aria2",
            "Fetches files for Foyer.",
            !p.aria2_broken && f.good("foyer-aria2", p.aria2),
        ),
        "",
    );
    let aria = if p.aria2_broken {
        broken(aria, ctx, "but downloads inside Foyer do not work")
    } else {
        ctx.ours(aria, "foyer-aria2")
    };

    let music = done(
        Step::new(
            "x.ytdlp",
            "yt-dlp",
            "Finds a game's music online.",
            p.yt_dlp,
        ),
        "Switch it on in How Foyer behaves.",
    );
    let music = if music.ready {
        music
    } else {
        ctx.repo(music, &["yt-dlp"])
    };

    let programs = vec![
        fold(
            "spotify",
            "Spotify",
            "Music in the guide",
            vec![
                spotify.into(),
                Item::Text("Playlists inside Foyer are not offered here.".into()).into(),
            ],
        ),
        fold(
            "web",
            "Web, YouTube",
            "Brave Origin, the only browser Foyer can use",
            web,
        ),
        fold(
            "downloads",
            "Downloads",
            "aria2 fetches files for Foyer",
            vec![aria.into()],
        ),
        fold(
            "music",
            "Theme music",
            "Finds a game's music online",
            vec![music.into()],
        ),
    ];

    let mut art = Step::new(
        "x.sgdb",
        "Artwork key",
        "Free. Make a key on their page, then paste it here.",
        f.steamgrid_key,
    )
    .hand()
    .not_in_all()
    .button("Open page", Action::OpenUrl(SGDB_PAGE.into()))
    .field("sgdb", "SteamGridDB key");
    if art.ready {
        art.why = "A key is saved. Paste a new one to replace it.".into();
    }
    let mut artwork = steps(&[
        "1. Open page. Sign in with your Steam account.",
        "2. Make an API key there, copy it and paste it below.",
    ]);
    artwork.push(art.into());
    let steamgrid = f.good("foyer-steamgrid", p.steamgrid);
    let mod_ready = steamgrid && f.lutris.steamgrid_on;
    let mut covers = Step::new(
        "x.covers",
        "Artwork inside Lutris",
        "Covers and logos while you use Lutris itself.",
        mod_ready,
    )
    .not_in_all();
    if !mod_ready {
        covers = if steamgrid {
            covers.line("/usr/lib/lutris-steamgrid/install.sh")
        } else if f.lutris_newer() {
            covers.unavailable("Needs our Lutris")
        } else {
            ctx.ours(covers, "foyer-steamgrid")
                .after(!f.ours_current("foyer-lutris"), "our Lutris")
        };
    }
    artwork.push(covers.into());

    let mut igdb = Step::new(
        "x.igdb",
        "IGDB keys",
        "Free. Needs a Twitch account with two-step sign-in.",
        f.igdb_key,
    )
    .hand()
    .not_in_all()
    .button("Open page", Action::OpenUrl(IGDB_PAGE.into()))
    .field("igdb.id", "Client ID")
    .field("igdb.secret", "Client secret");
    if igdb.ready {
        igdb.why = "Keys are saved. Paste new ones to replace them.".into();
    }
    let keys = vec![
        fold(
            "artwork",
            "Artwork",
            "Covers and logos from SteamGridDB",
            artwork,
        ),
        fold(
            "details",
            "Game details",
            "Descriptions and trailers from IGDB",
            {
                let mut list = steps(&[
                    "1. Open page. Sign in to Twitch, with two-step sign-in on.",
                    "2. Register Your Application: any free name, address http://localhost,",
                    "category Application Integration, type Confidential.",
                    "3. Press Manage. Copy the Client ID, then press New Secret and copy that.",
                ]);
                list.push(igdb.into());
                list
            },
        ),
        fold(
            "nexus",
            "Nexus Mods",
            "Mod downloads",
            vec![
                Step::new(
                    "x.nexus",
                    "Nexus Mods key",
                    "Type it inside Foyer: Settings, then Nexus Mods.",
                    false,
                )
                .unavailable("In Foyer")
                .into(),
                Item::Text("The key is on nexusmods.com: your avatar, Settings, API keys.".into())
                    .into(),
            ],
        ),
    ];

    let shots = if f.system.kde {
        vec!["wireplumber", "spectacle"]
    } else {
        vec!["wireplumber"]
    };
    let sound = Step::new(
        "x.sound",
        "Sound and screenshot tools",
        "For the volume controls and screenshots.",
        p.wpctl && (!f.system.kde || p.spectacle),
    );
    let sound = if sound.ready {
        sound.one_line()
    } else {
        ctx.repo(sound, &shots)
    };

    let mut page = Page::titled(
        "Extras",
        "Open the ones you want. Everything here can wait.",
    )
    .block(Some("Programs"), programs)
    .block(Some("Keys and accounts"), keys)
    .block(Some("Also useful"), vec![sound.into()]);
    page.kicker = ", optional";
    page.footer_note = "You can come back to this page any time.".into();
    page
}

const AWAY: [(&str, &str, &str); 3] = [
    (
        "pause",
        "Pause",
        "Can hang some games and drop online matches.",
    ),
    ("mute", "Mute", "The game keeps running without sound."),
    ("keep", "Keep running", "The game keeps running with sound."),
];

/// The values of the "When you leave a game" pick, in order.
pub(crate) fn away_value(picked: usize) -> &'static str {
    AWAY.get(picked).map_or("pause", |a| a.0)
}

pub(super) fn behave(ctx: &Ctx) -> Page {
    let f = ctx.facts;
    let c = ctx.config;
    let mut screens = vec![("".to_owned(), "Main screen".to_owned(), String::new())];
    screens.extend(
        f.screens
            .iter()
            .map(|s| (s.clone(), s.clone(), String::new())),
    );
    // a screen that is not plugged in now stays chosen
    if !c.output.is_empty() && !f.screens.contains(&c.output) {
        screens.push((c.output.clone(), c.output.clone(), String::new()));
    }
    let set = screens.iter().position(|s| s.0 == c.output).unwrap_or(0);
    let screen = PickView {
        id: "screen".into(),
        name: "Screen".into(),
        why: "Where Foyer opens.".into(),
        picked: ctx.choice("screen", set),
        options: screens,
        list: true,
    };
    let set = AWAY
        .iter()
        .position(|a| a.0 == c.game_while_away)
        .unwrap_or(0);
    let picked = ctx.choice("away", set).min(AWAY.len() - 1);
    let away = PickView {
        id: "away".into(),
        name: "When you leave a game".into(),
        why: AWAY[picked].2.into(),
        options: AWAY
            .iter()
            .map(|a| (a.0.into(), a.1.into(), String::new()))
            .collect(),
        picked,
        list: false,
    };
    let music = theme_music(f.nxe_text.as_deref());
    let mut page = Page::titled(
        "How Foyer behaves",
        "You can change all of these later in Foyer's settings.",
    )
    .block(Some("Screen and controls"), vec![Item::Pick(screen).into()])
    .block(
        Some("While you play"),
        vec![
            Item::Pick(away).into(),
            switch(
                "focus",
                "Come back when a game ends",
                "Foyer moves to the front by itself.",
                ctx.on("focus", c.take_focus),
            ),
        ],
    )
    .block(
        Some("Online and sound"),
        vec![
            switch(
                "online",
                "Look up games online",
                "Descriptions, ratings and trailers. Sends game names to those sites.",
                ctx.on("online", c.online_details),
            ),
            switch(
                "music",
                "Play theme music",
                "Searches YouTube for the music of your games, by their names and years.",
                ctx.on("music", music),
            ),
            switch(
                "login",
                "Start Foyer when you sign in",
                "Opens by itself after your PC starts.",
                ctx.on("login", f.autostart),
            ),
        ],
    );
    page.kicker = "";
    page
}

/// Theme music comes from the net only when both of Foyer's switches are on: the first one is unless set otherwise, the
/// second one is not.
pub(crate) fn theme_music(nxe: Option<&str>) -> bool {
    let doc = nxe.and_then(|t| t.parse::<toml_edit::DocumentMut>().ok());
    [("game-themes", true), ("game-themes-online", false)]
        .iter()
        .all(|(k, or)| {
            doc.as_ref()
                .and_then(|d| d.get(k))
                .and_then(|i| i.as_bool())
                .unwrap_or(*or)
        })
}

/// The command of the "Keep Foyer on this PC" row.
pub(crate) fn keep_command(file: &std::path::Path) -> Option<Cmd> {
    // the file itself, not the mounted image: a copied line has to work after the window is closed
    let run = quote(file.to_str()?)?;
    Some(Cmd::Line {
        line: format!("{run} --install"),
        stop: true,
    })
}
