//! Mock data for the API tests: the library of the test theme's conformance, widget and geometry
//! tests (through `HubLite`) and of the `api_gallery` example, in the cases normal, empty, one
//! game, 5000, long names, right-to-left names, no art, one running, hidden, no trailer and
//! unknown fields. Deterministic: the same call gives the same data. (The `--mock <N>` library
//! of `lco-theme dev` is not this one.)

use super::actions::{ActionRegistry, Ctx, Scope};
use super::fields::FieldSet;
use super::fill::*;
use super::forms::{FormState, Rule};
use super::media::{MediaBuilder, accent_of};
use super::mirror::*;
use super::nav::NavState;
use super::textentry::{Layout, OpenSpec, TextEntry};
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

const NAMES: &[&str] = &[
    "Aurora Drift",
    "Brightwater",
    "Castle of Cinders",
    "Dust & Echoes",
    "Emberfall",
    "Fathom",
    "Glasswing",
    "Hollow Harvest",
    "Iron Orchard",
    "Juniper Run",
    "Kestrel",
    "Lantern Keep",
    "Mossgate",
    "Nightmarket",
    "Orbital Garden",
    "Paper Tigers",
    "Quarry",
    "Riverlight",
    "Saltmarsh",
    "Tin Soldiers",
    "Umbra",
    "Vesper",
    "Wildfire Court",
    "Xenolith",
    "Yarrow",
    "Zephyr Tide",
];
const RUNNERS: &[(&str, &str)] = &[
    ("wine", "Wine"),
    ("linux", "Linux"),
    ("steam", "Steam"),
    ("libretro", "RetroArch"),
    ("dolphin", "Dolphin"),
];

/// What a mock library contains.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Case {
    /// 42 games with a mix of everything.
    Normal,
    /// no games.
    Empty,
    /// exactly one game.
    One,
    /// 5000 games.
    Many,
    /// very long names.
    LongNames,
    /// right-to-left and mixed-script names.
    Rtl,
    /// no game has art (generated tiles only).
    NoArt,
    /// one game is running.
    Running,
    /// some games are hidden.
    Hidden,
    /// no video anywhere.
    NoTrailer,
    /// the selected game has fields in every state, including unknown ones.
    UnknownFields,
}

/// The deterministic key of mock game `i` (same shape as a minted key).
pub fn key(i: usize) -> String {
    format!(
        "g1-{:016x}",
        (i as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15)
    )
}

fn name_of(case: Case, i: usize) -> String {
    match case {
        Case::LongNames => format!(
            "{} {}: the definitely extremely long edition of the game with a subtitle that keeps going and going (Director's Cut, Remastered) {}",
            NAMES[i % NAMES.len()],
            i + 1,
            "\u{2014} part ".to_string() + &(i + 1).to_string()
        ),
        Case::Rtl => match i % 4 {
            0 => format!("\u{644}\u{639}\u{628}\u{629} {}", i + 1),
            1 => format!("\u{5de}\u{5e9}\u{5d7}\u{5e7} {}", i + 1),
            2 => format!("{} \u{6e5}\u{6f1}", NAMES[i % NAMES.len()]),
            _ => format!("\u{30b2}\u{30fc}\u{30e0} {}", i + 1),
        },
        _ => {
            let base = NAMES[i % NAMES.len()];
            if i < NAMES.len() {
                base.to_string()
            } else {
                format!("{} {}", base, i / NAMES.len() + 1)
            }
        }
    }
}

/// A small generated picture: a diagonal gradient from the seed's hue with a bright band, so
/// two shapes or two seeds never look alike. `alpha_edge` makes the corners transparent (a logo).
fn art(w: u32, h: u32, seed: u32, alpha_edge: bool) -> Image {
    let mut buf = SharedPixelBuffer::<Rgba8Pixel>::new(w, h);
    let px = buf.make_mut_slice();
    let hue = (seed % 24) as f32 * 15.0;
    let a = super::media::hsv(hue, 0.6, 0.7);
    let b = super::media::hsv(hue + 50.0, 0.7, 0.3);
    for y in 0..h {
        for x in 0..w {
            let t = (x as f32 / w as f32 * 0.5 + y as f32 / h as f32 * 0.5).clamp(0.0, 1.0);
            let band = ((x + y) % 24) < 3;
            let mut c = [0u8; 3];
            for i in 0..3 {
                c[i] = (f32::from(a[i]) * (1.0 - t) + f32::from(b[i]) * t) as u8;
                if band {
                    c[i] = c[i].saturating_add(50);
                }
            }
            let edge = alpha_edge && (x < w / 8 || x >= w - w / 8);
            px[(y * w + x) as usize] = Rgba8Pixel {
                r: c[0],
                g: c[1],
                b: c[2],
                a: if edge { 0 } else { 255 },
            };
        }
    }
    Image::from_rgba8(buf)
}

/// The art mock game `i` has. `NoArt` has none. Otherwise the games differ on purpose: most
/// have a tall cover, some a square one, a wide one, only a hero, or a 1x1 placeholder that the
/// builder must reject.
pub fn media_builder(case: Case, i: usize) -> MediaBuilder {
    if case == Case::NoArt {
        return MediaBuilder::default();
    }
    let seed = i as u32;
    let mut m = MediaBuilder::default();
    match i % 13 {
        7 => m.cover = Some(art(1, 1, seed, false)),
        _ if i % 8 == 2 => {}
        _ if i % 6 == 3 => m.cover = Some(art(96, 96, seed, false)),
        _ if i % 9 == 5 => m.cover = Some(art(128, 72, seed, false)),
        _ => m.cover = Some(art(80, 120, seed, false)),
    }
    if i.is_multiple_of(2) {
        m.hero = Some(art(192, 108, seed + 7, false));
    }
    if i.is_multiple_of(3) {
        m.logo = Some(art(96, 32, seed + 3, true));
    }
    if i.is_multiple_of(5) {
        m.icon = Some(art(32, 32, seed + 5, false));
    }
    m.accent = Some(accent_of(&key(i)));
    m
}

fn index_of(k: &str) -> usize {
    (0..5000).find(|i| key(*i) == k).unwrap_or(0)
}

/// One mock game.
pub fn game(case: Case, i: usize) -> Game {
    let k = key(i);
    let name = name_of(case, i);
    let (runner, label) = RUNNERS[i % RUNNERS.len()];
    let mut g = Game::new(&k, &name);
    g.slug = name.to_lowercase().replace(' ', "-");
    g.runner = runner.into();
    g.runner_label = label.into();
    g.side_lines = format!("{label}\n12 hours\nPlayed yesterday");
    g.platform = if runner == "dolphin" {
        "Nintendo GameCube".into()
    } else {
        "Linux".into()
    };
    g.store = if runner == "steam" {
        "steam".into()
    } else {
        "lutris".into()
    };
    g.favourite = i % 5 == 1;
    g.hidden = (case == Case::Hidden && i % 4 == 3) || (case == Case::Normal && i % 19 == 13);
    if i % 10 == 6 && case != Case::Running {
        g.installed = false;
        g.state = "not-installed".into();
    } else if i % 17 == 9 {
        g.state = "updating".into();
        g.progress = 0.4;
    }
    g.is_new = i % 11 == 4;
    g.playtime_s = ((i * 7919) % 90_000) as i32;
    if g.store == "steam" {
        // a Steam game either has an imported time of 0 (really never played) or none at all
        match i % 10 {
            2 => g.playtime_s = -1,
            7 => g.playtime_s = 0,
            _ => {}
        }
    }
    g.playtime_text = if g.playtime_s <= 0 {
        String::new()
    } else {
        format!("{} h", g.playtime_s / 3600 + 1)
    };
    g.last_played_s = if i.is_multiple_of(3) {
        -1
    } else {
        1_700_000_000 - (i as i32) * 86_400
    };
    g.last_played_text = if g.last_played_s < 0 {
        String::new()
    } else {
        format!("{} days ago", i + 1)
    };
    g.subtitle = format!(
        "{label}{}",
        if g.playtime_text.is_empty() {
            String::new()
        } else {
            format!(", {} played", g.playtime_text)
        }
    );
    g.apply_media(&media_builder(case, i).build(&k));
    g.accent = accent_of(&k);
    g.has_accent = true;
    // the core badge set, built the way the hub builds it
    g.badges = super::badges::core_badges(&super::badges::Flags {
        not_installed: !g.installed,
        favourite: g.favourite,
        hidden: g.hidden,
        running: false,
        is_new: g.is_new,
        completed: i % 7 == 2,
        update: g.state == "updating",
        achievements: (i % 5 == 1).then_some((12, 40)),
    });
    if case == Case::Running && i == 0 {
        g.running = true;
        g.state = "running".into();
    }
    g
}

fn count(case: Case, n: usize) -> usize {
    match case {
        Case::Empty => 0,
        Case::One => 1,
        Case::Many => 5000,
        _ => n,
    }
}

/// The games of a case. `n` is used for the cases without a fixed size.
pub fn games(case: Case, n: usize) -> Vec<Game> {
    (0..count(case, n)).map(|i| game(case, i)).collect()
}

/// The clock of the mock: the provenance ages are computed against it, so they never change.
const MOCK_NOW: i64 = 1_700_000_000;

fn fields_for(case: Case, g: &Game) -> Vec<Field> {
    let mut s = FieldSet::new();
    s.put(Field::text("playtime", "Played", "duration", "stats", &g.playtime_text).ordered(1));
    s.put(
        Field::text(
            "last_played",
            "Last played",
            "date",
            "stats",
            &g.last_played_text,
        )
        .ordered(2),
    );
    s.put(
        Field::text("genre", "Genre", "text", "about", "Action RPG")
            .with_source("steam-local", "Steam")
            .with_as_of(MOCK_NOW - 2 * 86_400)
            .ordered(1),
    );
    s.put(Field::text("developer", "Developer", "text", "about", "Mock Studio").ordered(2));
    s.put(
        Field::text("protondb_tier", "ProtonDB", "tier", "badges", "Gold")
            .colored(slint::Color::from_rgb_u8(255, 200, 80))
            .with_source("protondb", "ProtonDB")
            .with_as_of(MOCK_NOW - 86_400)
            .stale()
            .ordered(1),
    );
    s.put(Field::loading("hltb_main", "Main story", "duration", "stats").ordered(3));
    s.put(Field::text(
        "x.demo.note",
        "Extension note",
        "text",
        "demo",
        "Shown in the generic list",
    ));
    s.put(Field::text("disk_size", "Disk", "text", "system", "12.4 GB").ordered(1));
    if case == Case::UnknownFields {
        s.put(Field::unknown(
            "release_date",
            "Release date",
            "date",
            "about",
        ));
        s.put(Field::number(
            "hltb_plus",
            "Main + extras",
            "duration",
            "stats",
            f32::NAN,
            "",
        ));
        s.put(Field::text(
            "short_description",
            "Summary",
            "text",
            "about",
            "",
        ));
        s.put(Field::text("overridden", "Edited by you", "text", "details", "Mine").overridden());
        // every other core field id (lco-ext CORE_FIELDS), so that all 19 are here in the
        // states a theme must draw: value, loading, unknown, stale
        s.put(Field::controller("controller_support", "Controller", "badges", "full").ordered(2));
        s.put(Field::edition("edition", "Edition", "about", "Deluxe Edition").ordered(3));
        s.put(Field::text("maturity_rating", "Age rating", "text", "about", "PEGI 16").ordered(4));
        s.put(
            Field::text("publisher", "Publisher", "text", "about", "Mock Publishing")
                .with_source("steam-local", "Steam")
                .with_as_of(MOCK_NOW - 40 * 86_400)
                .stale()
                .ordered(5),
        );
        s.put(Field::loading("franchise", "Franchise", "text", "about").ordered(6));
        s.put(Field::loading("hltb_complete", "Completionist", "duration", "stats").ordered(4));
        s.put(Field::modes("game_modes", "Modes", "about", &["Single-player", "Co-op"]).ordered(8));
        s.put(
            Field::number(
                "achievements",
                "Achievements",
                "number",
                "stats",
                12.0,
                "12 / 40",
            )
            .ordered(5),
        );
        s.put(
            Field::text(
                "features",
                "Features",
                "list",
                "about",
                "Cloud saves, Remote Play",
            )
            .ordered(9),
        );
    }
    let mut v = s.into_vec();
    super::fields::stamp_ages(&mut v, MOCK_NOW);
    v
}

/// The selected-game detail for a game.
pub fn detail(case: Case, g: &Game) -> GameDetail {
    let mut media = media_builder(case, index_of(&g.key)).build(&g.key);
    media.accent = accent_of(&g.key);
    media.has_accent = true;
    media.has_video = !matches!(case, Case::NoTrailer);
    GameDetail {
        game: g.clone(),
        media,
        // reserved, empty in the real app too: the text lives in the field `short_description`
        description: String::new(),
        fields: fields_for(case, g),
        screenshots: vec![],
        versions: vec![],
        loading: false,
        shots: vec![],
        ..Default::default()
    }
}

fn collection(id: &str, name: &str, kind: &str, count: i32, active: bool) -> Collection {
    Collection {
        id: id.into(),
        name: name.into(),
        kind: kind.into(),
        count,
        active,
        can_rename: kind == "category",
        can_delete: kind == "category",
        ..Default::default()
    }
}

/// A full state for a case, ready to `push`. Also returns the nav state and the text entry so a
/// test can drive layers.
#[allow(clippy::field_reassign_with_default)]
pub fn state(case: Case, n: usize) -> (ApiState, NavState, TextEntry) {
    let gs = games(case, n);
    let visible: Vec<Game> = if matches!(case, Case::Hidden | Case::Normal) {
        gs.iter().filter(|g| !g.hidden).cloned().collect()
    } else {
        gs.clone()
    };
    let recent: Vec<Game> = visible
        .iter()
        .filter(|g| g.last_played_s >= 0)
        .take(10)
        .cloned()
        .collect();
    let favs: Vec<Game> = visible
        .iter()
        .filter(|g| g.favourite)
        .take(20)
        .cloned()
        .collect();
    let mut st = ApiState::default();
    st.lco = LcoState {
        preview: false,
        features: ["extensions", "properties", "audio"]
            .iter()
            .map(|s| s.to_string())
            .collect(),
        app_version: "0.3.0-mock".into(),
        locale: "en".into(),
        rtl: case == Case::Rtl,
        screen_w: 1920.0,
        screen_h: 1080.0,
        dev_mode: true,
        revision: 0,
        ..Default::default()
    };
    // 1.9: a look as data, so that Tokens, Motion and the slots have something to carry
    st.style.tokens = [
        ("background", serde_json::json!("#101820")),
        ("accent", serde_json::json!("#ff79c6")),
        ("radius", serde_json::json!(12)),
        ("weight", serde_json::json!(500)),
        ("lift", serde_json::json!(1.1)),
        ("font", serde_json::json!("slot:face")),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect();
    st.style.slot_fonts.insert("face".into(), "Inter".into());
    st.themes.slots = vec![DropSlot {
        id: "background".into(),
        kind: "picture".into(),
        label: "Background".into(),
        help: "Behind every page".into(),
        size: "1920x1080".into(),
        state: "theme".into(),
        file: "background.png".into(),
    }];
    st.input.pad_battery = 60;
    st.input.pad_battery_bars = 2;
    st.input.pad_battery_text = "60 %".into();
    st.input.pad_charging = true;
    st.input.pad_model = "ds4".into();
    st.input.down = "a".into();
    st.style.params = vec![
        Param {
            key: "columns".into(),
            kind: "slider".into(),
            num: 6.0,
            ..Default::default()
        },
        Param {
            key: "accent".into(),
            kind: "color".into(),
            color: slint::Color::from_rgb_u8(255, 121, 198),
            ..Default::default()
        },
    ];
    st.style.variant = "default".into();
    st.style.palette = "dracula".into();
    st.nav_roots = [
        "home:Home:home",
        "library:Library:library",
        "search:Search:search",
        "settings:Settings:settings",
    ]
    .iter()
    .map(|s| {
        let p: Vec<&str> = s.split(':').collect();
        NavRoot {
            id: p[0].into(),
            label: p[1].into(),
            route: p[2].into(),
            enabled: true,
            active: p[0] == "home",
            ..Default::default()
        }
    })
    .collect();
    let sel = visible.first();
    st.library = LibraryState {
        group_modes: vec![
            Choice::new("none", "No grouping"),
            Choice::new("runner", "Runner"),
        ],
        group_by: "none".into(),
        sort_desc: false,
        total: gs.len() as i32,
        hidden_count: gs.iter().filter(|g| g.hidden).count() as i32,
        view_id: "all".into(),
        view_title: "All games".into(),
        view_subtitle: format!("{} games", visible.len()),
        view_kind: "all".into(),
        tabs: vec![
            collection("all", "All", "all", visible.len() as i32, true),
            collection("recent", "Recent", "recent", recent.len() as i32, false),
            collection("fav", "Favourites", "favourites", favs.len() as i32, false),
        ],
        collections: vec![
            collection("fav", "Favourites", "favourites", favs.len() as i32, false),
            collection("rpg", "RPG", "category", 4, false),
        ],
        shelves: vec![
            Section {
                id: "recent".into(),
                title: "Recently played".into(),
                kind: "recent".into(),
                count: recent.len() as i32,
                games: recent.clone().into(),
                ..Default::default()
            },
            Section {
                id: "favourites".into(),
                title: "Favourites".into(),
                kind: "favourites".into(),
                count: favs.len() as i32,
                games: favs.clone().into(),
                ..Default::default()
            },
        ],
        recent: recent.clone().into(),
        favourites: favs.into(),
        sort: "name".into(),
        sort_label: "Name".into(),
        sorts: vec![
            Choice {
                checked: true,
                ..Choice::new("name", "Name")
            },
            Choice::new("played", "Last played"),
            Choice::new("time", "Play time"),
        ],
        facets: vec![Facet {
            field: "runner".into(),
            label: "Runner".into(),
            kind: "list".into(),
            values: vec![FacetValue {
                value: "wine".into(),
                label: "Wine".into(),
                count: 9,
                active: false,
                has_count: true,
                ..Default::default()
            }],
            ..Default::default()
        }],
        filters: vec![],
        selected: sel.map(|g| detail(case, g)).unwrap_or_default(),
        has_selected: sel.is_some(),
        loading: false,
        active_tab: 0,
        groups: vec![],
        // 1.3: not grouped, so no section holds the selection
        selected_section_index: -1,
        selected_in_section: -1,
        selected_index: 0,
        games: visible.clone().into(),
        ..Default::default()
    };
    if let Some(g) = gs.iter().find(|g| g.running) {
        st.session.running = vec![RunningInfo {
            key: g.key.clone(),
            name: g.name.clone(),
            tile: g.tile.clone(),
            state: "running".into(),
            uptime_text: "12 min".into(),
            can_stop: true,
            steam: false,
            tile_generated: false,
        }];
        st.session.primary = st.session.running[0].clone();
    }
    st.search = SearchState {
        query: "mock".into(),
        results: visible.iter().take(8).cloned().collect(),
        result_count: visible.len().min(8) as i32,
        recent_queries: vec!["doom".into(), "zelda".into()],
        scopes: vec![
            Choice {
                checked: true,
                ..Choice::new("all", "All")
            },
            Choice::new("installed", "Installed"),
        ],
        scope: "all".into(),
    };
    let reg = ActionRegistry::with_core();
    let ctx = Ctx {
        has_game: sel.is_some(),
        installed: true,
        running: sel.is_some_and(|g| g.running),
        can_stop: true,
        favourite: sel.is_some_and(|g| g.favourite),
        any_running: !st.session.running.is_empty(),
        playing_name: st.session.primary.name.clone(),
        categories: Some(1),
        ..Default::default()
    };
    st.actions = ActionsState {
        menu_target_kind: "game".into(),
        menu_target_id: sel.map(|g| g.key.clone()).unwrap_or_default(),
        game: reg.resolve(Scope::Game, &ctx),
        menu: reg.resolve(Scope::Game, &ctx),
        menu_title: sel.map(|g| g.name.clone()).unwrap_or_default(),
        menu_depth: 1,
        main: reg.resolve(Scope::Main, &ctx),
        power: reg.resolve(Scope::Power, &ctx),
        pause: reg.resolve(Scope::Pause, &ctx),
        ..Default::default()
    };
    st.modal.dialog = DialogSpec::confirm(
        "stop",
        "Stop this game?",
        "Unsaved progress will be lost.",
        "Stop",
        "Cancel",
        true,
    );
    st.modal.picker_title = "Add to category".into();
    st.modal.picker_items = vec![
        Choice {
            checked: true,
            ..Choice::new("rpg", "RPG")
        },
        Choice::new("co-op", "Co-op"),
    ];
    st.modal.picker_multi = true;
    st.toasts = vec![ToastItem::new("t1", "info", "Library updated", 3000)];
    let mut f = FormState::new("settings", "Settings", &["General", "Display"]);
    f.toggle(0, "show-hidden", "Show hidden games", false)
        .choice(
            0,
            "sort",
            "Sort",
            &[("name", "Name"), ("played", "Last played")],
            0,
        )
        .text(
            0,
            "opts",
            "Launch options",
            "text",
            "",
            "e.g. %command%",
            Rule::None,
        )
        .secret(0, "key", "API key", false)
        .number(1, "scale", "UI scale", false, 1.0, 0.5, 2.0, 0.25, "x");
    st.form = f.to_form();
    st.themes = ThemesState {
        installed: vec![ThemeInfo {
            id: "base".into(),
            name: "Base".into(),
            status: "ok".into(),
            active: true,
            author: "Lutris Console".into(),
            version: "1.0".into(),
            ..Default::default()
        }],
        active_id: "base".into(),
        font_scale: 1.0,
        motion_scale: 1.0,
        variant_id: "default".into(),
        palette_id: "dracula".into(),
        variants: vec![Choice {
            checked: true,
            ..Choice::new("default", "Default")
        }],
        palettes: vec![Choice {
            checked: true,
            ..Choice::new("dracula", "Dracula")
        }],
        ..Default::default()
    };
    st.extensions.installed = vec![ExtensionInfo {
        id: "hello-metadata".into(),
        name: "Hello metadata".into(),
        version: "1.0.0".into(),
        state: "idle".into(),
        enabled: true,
        kinds: vec!["metadata".into()],
        permissions: vec![PermissionItem {
            id: "network".into(),
            label: "Network".into(),
            level: "medium".into(),
            granted: true,
            ..Default::default()
        }],
        ..Default::default()
    }];
    st.system = SystemState {
        time_text: "20:15".into(),
        date_text: "Sat 21 Nov".into(),
        user_name: "Player".into(),
        user_initial: "P".into(),
        ..Default::default()
    };
    st.panels_game = vec![Panel {
        id: "saves".into(),
        title: "Saves".into(),
        source: "core".into(),
        rows: vec![
            PanelRow::new("r1", "kv", "Last backup", "yesterday"),
            PanelRow::new("r2", "button", "Back up now", ""),
        ],
        byline: String::new(),
    }];
    st.stats = StatsState {
        labels: vec!["Mon".into(), "Tue".into()],
        series: vec![StatSeries {
            id: "s".into(),
            label: "Hours".into(),
            values: vec![1.0, 2.0],
            ..Default::default()
        }],
        heat: vec![0.0, 0.5, 1.0],
        sessions: vec![SessionRow {
            game_key: key(0),
            game_name: "Aurora Drift".into(),
            start_text: "Today".into(),
            duration_text: "1 h".into(),
            ..Default::default()
        }],
        ranges: vec![Choice::new("30d", "30 days")],
        metrics: vec![Choice::new("playtime", "Play time")],
        ..Default::default()
    };
    st.achievements = AchievementsState {
        state: "value".into(),
        unlocked: 1,
        total: 2,
        percent: 0.5,
        items: vec![
            AchievementItem {
                unlocked: true,
                ..AchievementItem::new("a", "First steps")
            },
            AchievementItem::new("b", "Hidden one"),
        ],
        sources: "Mock".into(),
        ..Default::default()
    };
    st.attract.item = sel.map(|g| detail(case, g)).unwrap_or_default();
    st.attract.clock_text = "20:15".into();
    st.online.available = true;
    st.online.players = 12_345;
    st.online.players_text = "12,345".into();
    st.online.news = vec![NewsItem {
        key: "n1".into(),
        title: "Patch notes".into(),
        text: "What is new in this version.".into(),
        date_text: "Today".into(),
        source: "Mock".into(),
        is_new: true,
        byline: "Today   \u{b7}   Mock".into(),
        second: "NEW".into(),
        flag_text: "NEW".into(),
        ..Default::default()
    }];
    st.artwork.available = true;
    st.saves.available = true;
    st.saves.enabled = true;
    st.saves.state = "ready".into();
    st.saves.backups = vec![SaveBackup {
        id: "b1".into(),
        when_text: "2 December 2026, 01:22".into(),
        ..Default::default()
    }];
    st.music = MusicState {
        there: true,
        playing: true,
        song: true,
        title: "Mock Song".into(),
        artist: "Mock Band".into(),
        at: "1:02".into(),
        full: "3:30".into(),
        part: 0.3,
        has_volume: true,
        volume: 0.65,
        lists_available: true,
        items: vec![MusicItem {
            label: "Liked Songs".into(),
            detail: "120 songs".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    // 1.8: two channels, a profile, no avatar (the mock has no figure host)
    let panel = |g: &Game| ChannelItem {
        id: format!("game:{}", g.key),
        kind: "game".into(),
        label: g.name.clone(),
        detail: g.subtitle.clone(),
        game: g.clone(),
        has_game: true,
        art: g.cover.clone(),
        has_art: g.has_cover,
        enabled: true,
        ..Default::default()
    };
    let recent_items: Vec<ChannelItem> = recent.iter().map(panel).collect();
    let mut all_items: Vec<ChannelItem> = visible.iter().take(12).map(panel).collect();
    all_items.push(ChannelItem {
        id: "more".into(),
        kind: "more".into(),
        label: "All games".into(),
        icon: "library".into(),
        count: visible.len() as i32,
        has_count: true,
        enabled: true,
        ..Default::default()
    });
    let channel = |id: &str, label: &str, items: Vec<ChannelItem>| Channel {
        id: id.into(),
        label: label.into(),
        kind: "games".into(),
        count: items.len() as i32,
        empty_reason: if items.is_empty() {
            "Nothing here yet.".into()
        } else {
            String::new()
        },
        items,
        ..Default::default()
    };
    st.figures.channels = vec![
        channel("recent", "Recent", recent_items),
        channel("all", "All games", all_items),
    ];
    st.figures.name = "Player".into();
    st.figures.initial = "P".into();
    st.figures.facts = vec![Field {
        key: "games".into(),
        label: "Games".into(),
        kind: "text".into(),
        state: "value".into(),
        text: visible.len().to_string(),
        ..Default::default()
    }];
    if let Some(g) = recent.first() {
        st.figures.last = g.clone();
        st.figures.has_last = true;
    }
    let nav = NavState::new();
    let mut te = TextEntry::new();
    te.open(OpenSpec {
        owner: "search".into(),
        title: "Search".into(),
        layout: Layout::Text,
        ..Default::default()
    });
    te.cancel();
    (st, nav, te)
}

/// The NXE-only services (E3-4a) with every member filled: deterministic, none empty.
pub struct MockServices;

impl crate::services::Services for MockServices {
    fn pads(&self) -> crate::services::PadsState {
        crate::services::PadsState {
            managed: true,
            busy: true,
            items: vec![
                PadItem {
                    id: "pad-1".into(),
                    name: "Mock Pad One".into(),
                    kind: "xbox".into(),
                    connected: true,
                    battery: 80,
                    battery_bars: 3,
                    battery_text: "80 %".into(),
                    charging: true,
                },
                PadItem {
                    id: "pad-2".into(),
                    name: "Mock Pad Two".into(),
                    kind: "ps".into(),
                    connected: false,
                    battery: -1,
                    battery_bars: -1,
                    battery_text: String::new(),
                    charging: false,
                },
            ],
        }
    }
    fn modes(&self) -> crate::services::ModesState {
        crate::services::ModesState {
            available: true,
            game_key: "g1-mock".into(),
            state: "ready".into(),
            message: "Performance is on".into(),
            modes: vec![
                GraphicsMode {
                    id: "m1".into(),
                    name: "Performance".into(),
                    on_now: true,
                    last_used: true,
                    when_text: "12 December 2026, 17:40".into(),
                },
                GraphicsMode {
                    id: "m2".into(),
                    name: "Fidelity".into(),
                    on_now: false,
                    last_used: false,
                    when_text: "13 December 2026, 09:05".into(),
                },
            ],
            suggested_name: "Balanced".into(),
            can_put_back: true,
        }
    }
    fn intros(&self) -> crate::services::IntrosState {
        crate::services::IntrosState {
            available: true,
            section: 2,
            items: vec![IntroItem {
                title: "Mock Intro".into(),
                by: "Someone".into(),
                detail: "0:12, 340 likes".into(),
                image: art(8, 8, 3, false),
                has_image: true,
                on: true,
                have: true,
                line: "Mock Intro by Someone".into(),
            }],
            note: "The store has none.".into(),
            loading: true,
            busy: true,
        }
    }
    fn intro(&self) -> crate::services::IntroState {
        crate::services::IntroState {
            active: true,
            ready: true,
            frame: art(8, 4, 5, false),
            aspect: 2.0,
        }
    }
    fn avatar_pages(&self) -> crate::services::AvatarPagesState {
        crate::services::AvatarPagesState {
            cards: vec![AvatarCard {
                id: "me".into(),
                kind: "me".into(),
                label: "Me".into(),
                line: "In use".into(),
                number: "12 games".into(),
                number_key: "games".into(),
                figure: "me".into(),
                action: "editor".into(),
            }],
            edit_cards: vec![AvatarEditCard {
                id: "random".into(),
                label: "Random".into(),
                sign: "restart".into(),
                enabled: true,
                action: "".into(),
                parts: vec![0, 1],
                mirrored: true,
            }],
            edit_start: 1,
        }
    }
    fn shaders(&self) -> crate::services::ShadersState {
        crate::services::ShadersState::default()
    }
    fn downloads(&self) -> crate::services::DownloadsState {
        crate::services::DownloadsState::default()
    }
    fn mods_menu(&self) -> crate::services::ModsMenuState {
        crate::services::ModsMenuState::default()
    }
    fn mod_list(&self) -> crate::services::ModListState {
        crate::services::ModListState::default()
    }
    fn nexus(&self) -> crate::services::NexusState {
        crate::services::NexusState::default()
    }
    fn frames(&self) -> crate::services::FramesState {
        let words = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let tick = |at: f32, t: &str| FrameTick { at, text: t.into() };
        crate::services::FramesState {
            available: true,
            title: "1 game · 2 sessions".into(),
            subtitle: "2 sessions in ~/Documents/PresentMon".into(),
            sessions: vec![
                FrameSession {
                    title: "Mock Game".into(),
                    when: "Today, 20:10".into(),
                    length: "4:51".into(),
                    fps: "141".into(),
                    limit: "144".into(),
                    size: "1.2 MB".into(),
                    picked: true,
                    live: false,
                    art: art(8, 8, 1, false),
                    has_art: true,
                    initial: "M".into(),
                    level: 0,
                    key: "g1".into(),
                    game: 0,
                    second: "Today, 20:10 · 4:51".into(),
                    fps_text: "141 fps".into(),
                    tile: art(8, 8, 4, false),
                },
                FrameSession {
                    title: "Mock Game".into(),
                    when: "Yesterday".into(),
                    length: "9:02".into(),
                    fps: "88".into(),
                    limit: "".into(),
                    size: "2.0 MB".into(),
                    picked: false,
                    live: true,
                    art: art(8, 8, 2, false),
                    has_art: true,
                    initial: "M".into(),
                    level: 1,
                    key: "g1".into(),
                    game: 0,
                    second: "Recording".into(),
                    fps_text: "88 fps".into(),
                    tile: art(8, 8, 5, false),
                },
            ],
            games: vec![FrameGame {
                title: "Mock Game".into(),
                key: "g1".into(),
                art: art(8, 8, 3, false),
                has_art: true,
                initial: "M".into(),
                count: 2,
                first: 0,
                front: 0,
                when: "Today, 20:10".into(),
                fps: "141".into(),
                level: 0,
                live: true,
                picked: 1,
                second: "2 sessions".into(),
                fps_text: "141 fps".into(),
                header: "Mock Game · 2".into(),
                tile: art(8, 8, 6, false),
            }],
            selected: 0,
            loading: true,
            note: "A note".into(),
            heading: "Mock Game".into(),
            detail: "capture.csv · Vulkan · 41230 frames in 4:51".into(),
            tiles: vec![FrameTile {
                id: "avg".into(),
                label: "Average".into(),
                value: "141".into(),
                unit: "fps".into(),
                sub: "7.1 ms".into(),
                level: 0,
                meter: 0.8,
            }],
            vrr_shown: true,
            vrr_label: "VRR REFRESH RATE (MEDIAN)".into(),
            vrr_rate: "141".into(),
            vrr_unit: "Hz".into(),
            vrr_swing: "±4".into(),
            vrr_verdict: "stable".into(),
            vrr_level: 0,
            vrr_scale_shown: true,
            vrr_low: 0.2,
            vrr_high: 0.9,
            vrr_at: 0.6,
            vrr_scale_low: "48 (floor)".into(),
            vrr_scale_high: "144 (max)".into(),
            vrr_headline: "The refresh rate follows the game".into(),
            vrr_explanation: "It stayed inside the range.".into(),
            vrr_detail: "Lowest 120 Hz".into(),
            vrr_source: "From the recording".into(),
            chart_title: "Frame times (ms)".into(),
            chart_frames: "M 0 500 L 1000 400".into(),
            chart_area: "M 0 500 L 1000 400 L 1000 1000 L 0 1000 Z".into(),
            chart_display: "M 0 600 L 1000 600".into(),
            chart_legend: words(&["Between presents", "Between display changes"]),
            chart_y: vec![tick(0.0, "0"), tick(0.5, "8")],
            chart_x: vec![tick(0.0, "0:00"), tick(1.0, "4:51")],
            histogram_title: "Distribution".into(),
            histogram: vec![0.25, 1.0, 0.5],
            histogram_x: vec![tick(0.0, "5"), tick(1.0, "10")],
            warnings: words(&["A warning"]),
            comparing: true,
            compare_title: "Comparing 2 sessions".into(),
            compare_heads: words(&["Run A", "Run B"]),
            compare: vec![FrameCompareRow {
                id: "avg".into(),
                label: "Average".into(),
                values: words(&["141", "88"]),
                deltas: words(&["", "-38%"]),
                better: vec![0, -1],
                bars: vec![1.0, 0.6],
            }],
            compare_paths: words(&["M 0 1 L 1 2", "M 0 3 L 1 4"]),
            hero: art(16, 9, 4, false),
            has_hero: true,
            verdict: "Smooth".into(),
            verdict_level: 0,
            meta: words(&["Today", "4:51", "144 fps limit"]),
            empty_text: "Turn on PresentMon.".into(),
            open_game: 0,
            cursor_row: 1,
        }
    }
    fn pad_test(&self) -> crate::services::PadTestState {
        crate::services::PadTestState {
            active: true,
            title: "Mock Pad".into(),
            family: "playstation".into(),
            model: "dualsense".into(),
            buttons: 0b101,
            lx: 0.5,
            ly: -0.25,
            rx: -0.5,
            ry: 0.75,
            l_mag: 0.56,
            r_mag: 0.9,
            lt: 0.25,
            rt: 1.0,
            show_zones: true,
            dz_l_inner: 0.125,
            dz_l_outer: 0.875,
            dz_r_inner: 0.25,
            dz_r_outer: 0.75,
            dz_lt: 0.0625,
            dz_rt: 0.125,
            leave: 0.5,
            highlight: "left".into(),
        }
    }
    fn calibration(&self) -> crate::services::CalibrationState {
        crate::services::CalibrationState {
            step: "done".into(),
            stick: "left".into(),
            heading: "Calibration complete!".into(),
            body: "Check and see if you're happy with the result.".into(),
            lines: [
                "At rest the stick sat 2 % from the middle",
                "Fully pressed it reached 96 % of the way",
            ]
            .map(String::from)
            .to_vec(),
            buttons: ["Exit", "Try again", "Get help"].map(String::from).to_vec(),
            current: 0,
            hint: "Move with the D-pad: the stick is under test".into(),
            legend: ["Centre", "At rest", "Range", "When fully pressed"]
                .map(String::from)
                .to_vec(),
            turns: 6,
            turns_total: 6,
            progress: 1.0,
            rim: vec![0.96; 32],
            x: 0.02,
            y: -0.01,
            centre_verdict: "good".into(),
            range_verdict: "good".into(),
            rim_reached: vec![true; 32],
            written: "correction".into(),
            written_text: "Centre and range corrected".into(),
        }
    }
    fn guide_pages(&self) -> crate::services::GuidePagesState {
        crate::services::GuidePagesState {
            sub: "order".into(),
            items: vec![
                GuideRow {
                    id: "pad-1".into(),
                    label: "Mock Pad One".into(),
                    detail: "Player 1".into(),
                    enabled: true,
                    off: false,
                    pad: true,
                    wireless: true,
                    slot: 0,
                    up: false,
                    down: true,
                    ident: true,
                    family: "xbox".into(),
                    profile: "Default".into(),
                    checked: false,
                    battery: 60,
                    battery_bars: 2,
                    battery_text: "60 %".into(),
                    charging: true,
                    model: "xbox".into(),
                    link: "Bluetooth".into(),
                },
                GuideRow {
                    id: "pad-2".into(),
                    label: "Mock Pad Two".into(),
                    detail: "Player 2".into(),
                    enabled: false,
                    off: true,
                    pad: true,
                    wireless: false,
                    slot: 1,
                    up: true,
                    down: false,
                    ident: false,
                    family: "playstation".into(),
                    profile: String::new(),
                    checked: true,
                    battery: -1,
                    battery_bars: -1,
                    battery_text: String::new(),
                    charging: false,
                    model: "dualsense".into(),
                    link: "USB".into(),
                },
            ],
            current: 1,
            cell: 2,
            pressed: true,
            heading: "Controller order".into(),
            note: "Moved up".into(),
            family: "playstation".into(),
        }
    }
    fn channel_group(&self) -> crate::services::ChannelGroupState {
        let item = |id: &str, n: i32| ChannelItem {
            id: id.into(),
            kind: "game".into(),
            label: format!("Item {id}"),
            detail: "Detail".into(),
            icon: "game".into(),
            game: game(Case::Normal, n as usize),
            has_game: true,
            art: art(8, 8, n as u32, false),
            has_art: true,
            count: n,
            has_count: true,
            enabled: true,
            state: "ready".into(),
            badge: "new".into(),
            title: "Title".into(),
            art_full: true,
            face: "me".into(),
            figure_id: "fig".into(),
            sign: "star".into(),
            actions: vec![ActionItem {
                id: "game.stop".into(),
                label: "Quit".into(),
                enabled: true,
                sign: "stop".into(),
                ..Default::default()
            }],
            logo: art(8, 4, n as u32 + 1, false),
            has_logo: true,
            line: "Played yesterday".into(),
            covers: vec![
                art(4, 6, 1, false),
                art(4, 6, 2, false),
                art(4, 6, 3, false),
            ],
        };
        crate::services::ChannelGroupState {
            group: "recent".into(),
            group_label: "Recent".into(),
            group_detail: "What you played last".into(),
            sub: vec![Channel {
                id: "sub-1".into(),
                label: "Sub one".into(),
                kind: "games".into(),
                items: vec![item("a", 1), item("b", 2)],
                count: 2,
                at: 1,
                loading: true,
                empty_reason: "".into(),
                count_text: "2 games".into(),
                empty_label: "".into(),
                empty_detail: "".into(),
                arrange: true,
                left_out: vec![item("c", 3)],
            }],
            sub_current: 1,
            sub_empty: Channel {
                empty_reason: "none".into(),
                empty_label: "Nothing here".into(),
                empty_detail: "Play something".into(),
                ..Channel::default()
            },
        }
    }
    fn forms_facts(&self) -> crate::services::FormsFactsState {
        crate::services::FormsFactsState {
            facts_title: "Facts".into(),
            facts: vec![
                FormFact {
                    key: "name".into(),
                    label: "Name".into(),
                    value: "Mock Pad".into(),
                    note: "a note".into(),
                    kind: "text".into(),
                },
                FormFact {
                    key: "bat".into(),
                    label: "Battery".into(),
                    value: "80%".into(),
                    note: "".into(),
                    kind: "number".into(),
                },
            ],
            facts_foot: "Last seen today".into(),
            cursor_page: "pad-test".into(),
            cursor_row: 2,
            current: crate::mirror::Form {
                id: "mock-form".into(),
                title: "Mock".into(),
                pages: vec!["One".into(), "Two".into()],
                page: 1,
                rows: vec![crate::mirror::FormRow {
                    id: "r1".into(),
                    kind: "toggle".into(),
                    label: "Row".into(),
                    flag: true,
                    ..Default::default()
                }],
                level: "rows".into(),
                sub_row: 3,
                ..Default::default()
            },
        }
    }
    fn attract(&self) -> AttractState {
        let g = game(Case::Normal, 0);
        let media = MediaSet {
            tile: g.tile.clone(),
            cover: g.cover.clone(),
            has_cover: true,
            cover_aspect: 0.667,
            ..Default::default()
        };
        AttractState {
            active: true,
            mode: "slideshow".into(),
            lower: AttractLayer {
                key: g.key.clone(),
                film: false,
                media: media.clone(),
            },
            item: GameDetail {
                game: g.clone(),
                media,
                fields: vec![Field {
                    key: "runner".into(),
                    label: "Runner".into(),
                    text: "Wine".into(),
                    state: "value".into(),
                    ..Default::default()
                }],
                about: "A mock game.".into(),
                ..Default::default()
            },
            clock_text: "21:05".into(),
            elapsed_s: 7,
            ..Default::default()
        }
    }
    fn music(&self) -> MusicState {
        MusicState {
            there: true,
            playing: true,
            song: true,
            title: "Mock Song".into(),
            artist: "Mock Band".into(),
            album: "Mock Album".into(),
            has_cover: true,
            cover: art(8, 8, 9, false),
            at: "1:02".into(),
            full: "3:30".into(),
            part: 0.3,
            shuffle: true,
            again: 2,
            has_volume: true,
            volume: 0.65,
            lists_available: true,
            busy: true,
            opened: "Liked Songs".into(),
            items: vec![MusicItem {
                label: "Mock Track".into(),
                detail: "3:30".into(),
                image: art(4, 4, 2, false),
                has_image: true,
            }],
            game_music: true,
            game_key: "g1-mock".into(),
        }
    }
    fn online(&self) -> OnlineState {
        OnlineState {
            available: true,
            allowed: true,
            trailers: false,
            busy: true,
            game_key: "g1-mock".into(),
            players: 1234,
            players_text: "1,234 playing".into(),
            news: vec![NewsItem {
                key: "n1".into(),
                title: "Patch 1.2".into(),
                text: "Fixes.".into(),
                date_text: "Today".into(),
                source: "Mock".into(),
                image: art(4, 4, 6, false),
                has_image: true,
                is_new: true,
                hot: true,
                byline: "Today   \u{b7}   Mock".into(),
                second: "NEW".into(),
                flag_text: "NEW".into(),
            }],
            shot: art(8, 4, 4, false),
            has_shot: true,
            shot_index: 2,
        }
    }
    fn saves(&self) -> SavesState {
        SavesState {
            available: true,
            enabled: true,
            after_play: true,
            game_key: "g1-mock".into(),
            title: "Mock Game".into(),
            state: "ready".into(),
            message: "One backup".into(),
            busy: true,
            backups: vec![SaveBackup {
                id: "b1".into(),
                when_text: "2 December 2026, 01:22".into(),
                comment: "before the boss".into(),
                os: "linux".into(),
                locked: true,
            }],
        }
    }
    fn profile(&self) -> crate::services::ProfileState {
        let fact = |k: &str, l: &str, t: &str| Field {
            key: k.into(),
            label: l.into(),
            kind: "text".into(),
            state: "value".into(),
            text: t.into(),
            ..Default::default()
        };
        crate::services::ProfileState {
            name: "Mock Player".into(),
            initial: "M".into(),
            picture: art(8, 8, 1, false),
            has_picture: true,
            facts: vec![
                fact("games", "Games", "12"),
                fact("played", "Played", "34 h"),
            ],
            last: game(Case::Normal, 1),
            has_last: true,
            fact: fact("games", "Games", "12"),
            fact_several: true,
            fact_line: "12 games".into(),
            card: vec![Field {
                secondary: "games".into(),
                ..fact("games", "Games", "12")
            }],
            says: "Welcome back".into(),
            bars: vec![fact("bar1", "Bar", "half")],
            rows: vec![ActionItem {
                id: "r1".into(),
                label: "Row".into(),
                enabled: true,
                ..Default::default()
            }],
        }
    }
    fn creations(&self) -> crate::services::CreationsState {
        crate::services::CreationsState {
            list: vec![AvatarPreset {
                id: "p1".into(),
                label: "Past".into(),
                tone: "warm".into(),
            }],
            in_own: 3,
            shelf: Channel {
                id: "creations".into(),
                label: "Creations".into(),
                kind: "avatar".into(),
                count: 1,
                ..Default::default()
            },
        }
    }
    fn library_page(&self) -> crate::services::LibraryPageState {
        let col = |id: &str, n: i32| Collection {
            id: id.into(),
            name: id.to_uppercase(),
            count: n,
            enabled: true,
            ..Default::default()
        };
        let games = vec![game(Case::Normal, 0), game(Case::Normal, 1)];
        crate::services::LibraryPageState {
            games: games.clone(),
            groups: vec![Section {
                id: "steam".into(),
                title: "Steam".into(),
                games: GameList::from(games.clone()),
                count: 2,
                count_text: "2".into(),
                ..Default::default()
            }],
            recent: vec![games[1].clone()],
            favourites: vec![games[0].clone()],
            group_modes: vec![Choice::new("none", "None"), Choice::new("runner", "Runner")],
            sorts: vec![
                Choice::new("name", "Name"),
                Choice::new("last", "Last played"),
            ],
            sort_dir_text: "Z to A".into(),
            view_count_text: "7 games".into(),
            empty_reason: "none".into(),
            empty_note: "a note".into(),
            empty_action: "add".into(),
            empty_text: "nothing here".into(),
            empty_action_label: "Add a game".into(),
            hidden_count: 3,
            sort_index: 1,
            group_index: 1,
            collection_list: vec![col("all", 7), col("fav", 2)],
            collections: vec![col("all", 7)],
            tabs: vec![col("all", 7), col("recent", 3)],
            active_tab: 1,
            filter_summary: "2 filters".into(),
            group_by: "source".into(),
            rows: vec![
                LibraryRow {
                    heading: true,
                    group: 0,
                    at: 0,
                },
                LibraryRow {
                    heading: false,
                    group: 0,
                    at: 1,
                },
            ],
            selected_index: 4,
            selected_in_section: 2,
            selected_row: 1,
            selected_section: "s1".into(),
            selected_section_index: 3,
            sort: "name".into(),
            sort_desc: true,
            total: 7,
            view_id: "all".into(),
            view_kind: "all".into(),
            view_subtitle: "seven".into(),
            view_title: "All games".into(),
            sort_label: "Name".into(),
            facets: vec![],
            filters: vec![],
            side: SideGame {
                key: "g1".into(),
                name: "Game".into(),
                kind: "hero".into(),
                picture: art(16, 8, 5, false),
                logo: art(8, 4, 6, false),
                has_logo: true,
                facts: vec![FormFact {
                    key: "playtime".into(),
                    label: "Time played".into(),
                    value: "12 h".into(),
                    ..Default::default()
                }],
                about: "About it".into(),
            },
        }
    }
    fn scenery(&self) -> SceneryState {
        SceneryState {
            key: "game:1".into(),
            art: Image::default(),
            has_art: true,
            art_rev: 3,
            logo: Image::default(),
            has_logo: true,
            logo_rev: 2,
            place: LogoPlace {
                x: 0.25,
                y: 0.75,
                size: 0.5,
                set: true,
                ..Default::default()
            },
            cover_key: "game:1".into(),
            cover: Image::default(),
            has_cover: true,
        }
    }
    fn wide(&self) -> crate::services::WideState {
        crate::services::WideState {
            items: vec![WideCover {
                key: "k1".into(),
                at: 2,
                has_image: true,
                ..Default::default()
            }],
        }
    }
    fn logo_editor(&self) -> crate::logo::LogoView {
        crate::logo::LogoView {
            open: true,
            key: "k1".into(),
            name: "Game".into(),
            alone: true,
            draft: LogoPlace {
                x: 0.1,
                ..Default::default()
            },
            own: true,
            all: false,
            gliding: true,
            line_x: 0.5,
            line_y: 0.25,
            heading: "Place".into(),
            note: "note".into(),
            size_text: "50%".into(),
        }
    }
    fn artwork(&self) -> ArtworkState {
        ArtworkState {
            available: true,
            game_key: "k1".into(),
            title: "Game".into(),
            kind: "hero".into(),
            kinds: vec![Choice {
                id: "hero".into(),
                label: "Hero".into(),
                enabled: true,
                checked: true,
                ..Default::default()
            }],
            state: "ready".into(),
            message: "m".into(),
            items: vec![ArtItem {
                id: "a1".into(),
                by: "me".into(),
                width: 10,
                height: 5,
                ..Default::default()
            }],
            more: true,
            chosen: true,
        }
    }
    fn video(&self) -> VideoState {
        VideoState {
            active: true,
            aspect: 1.5,
            fade: 0.5,
            slot: "hero".into(),
            game_key: "k1".into(),
            kind: "trailer".into(),
            ready: true,
            ..Default::default()
        }
    }
    fn picker(&self) -> crate::services::PickerState {
        crate::services::PickerState {
            items: vec![Choice {
                id: "c1".into(),
                label: "One".into(),
                enabled: true,
                ..Default::default()
            }],
            multi: true,
            open: true,
            owner: "collection".into(),
            selected: 1,
            title: "Add to".into(),
            empty_text: "no choices".into(),
        }
    }
    fn search_page(&self) -> crate::services::SearchPageState {
        crate::services::SearchPageState {
            query: "zel".into(),
            count_text: "1 result".into(),
            empty_text: "none".into(),
            result_count: 1,
            results: vec![Game {
                key: "k1".into(),
                name: "Zelda".into(),
                ..Default::default()
            }],
        }
    }
    fn game_page_words(&self) -> crate::services::GamePageWords {
        crate::services::GamePageWords {
            empty_note: "nothing".into(),
            fresh: 4,
            start_line: "Starts in 2 min".into(),
            start_second: "Then 5 min".into(),
            fresh_text: "New".into(),
            mods_state: "count".into(),
            mods_text: "3 mods installed".into(),
            mods_detail: "2 updates on Nexus Mods".into(),
            mods_id: "dev.example.mods".into(),
            mods_button: true,
            play_label: "Continue".into(),
        }
    }
    fn actions_words(&self) -> crate::services::ActionsWords {
        let item = |id: &str, label: &str, group: &str| ActionItem {
            id: id.into(),
            label: label.into(),
            group: group.into(),
            enabled: true,
            ..Default::default()
        };
        crate::services::ActionsWords {
            game: vec![item("play", "Play", "game")],
            menu: vec![item("m1", "Open", "menu"), item("m2", "Remove", "menu")],
            menu_title: "Options".into(),
            menu_subtitle: "A game".into(),
            menu_depth: 2,
            menu_target_kind: "game".into(),
            menu_target_id: "g1".into(),
            main: vec![item("home", "Home", "main")],
            power: vec![ActionItem {
                quit: true,
                danger: true,
                ..item("quit", "Quit", "power")
            }],
            pause: vec![item("resume", "Resume", "pause")],
        }
    }
    fn guide_menu_words(&self) -> crate::services::GuideMenuWords {
        let item = |id: &str| ActionItem {
            id: id.into(),
            label: id.into(),
            enabled: true,
            ..Default::default()
        };
        crate::services::GuideMenuWords {
            player: vec![item("p1")],
            controllers: vec![item("c1"), item("c2")],
            system: vec![item("s1")],
            tabs: vec!["Home".into(), "Player".into()],
            empty: vec!["Nothing here".into()],
            quick_head: "Quick launch".into(),
            shelves: vec![item("sh1")],
            shelf_empty: vec!["No shelves".into()],
            share: vec![item("share.shot")],
            share_name: "Share".into(),
            all_tabs: vec!["Home".into(), "Player".into(), "Share".into()],
            tab_list: vec!["Home".into(), "Player".into(), "System".into()],
            tab_kinds: vec!["games".into(), "player".into(), "system".into()],
            tab_empty: vec!["Nothing here".into(), String::new(), String::new()],
            tab_start: 1,
            share_open: true,
            share_options: vec![item("share.save.30"), item("share.save.60")],
            menu_id: "share.save".into(),
            menu_items: vec![item("share.save.30"), item("share.save.60")],
            cards: vec![crate::mirror::GuideCard {
                id: "playing".into(),
                kind: "playing".into(),
                head: "Playing now".into(),
                title: "Game".into(),
                rows: vec![item("nav.resume")],
                capture: "c1".into(),
                ..Default::default()
            }],
            foot: crate::mirror::GuideCard {
                id: "playing".into(),
                kind: "playing".into(),
                head: "Playing now".into(),
                title: "Game".into(),
                line: "Playing for 5 min".into(),
                ..Default::default()
            },
        }
    }
    fn text_entry_words(&self) -> crate::services::TextEntryWords {
        let key = |label: &str, wide: i32| OskKey {
            label: label.into(),
            action: format!("key:{label}"),
            wide,
            kind: "char".into(),
            enabled: true,
            active: false,
        };
        crate::services::TextEntryWords {
            active: true,
            owner: "search".into(),
            title: "Search".into(),
            value: "ab".into(),
            layout: "text".into(),
            cursor: 1,
            before_cursor: "a".into(),
            max_length: 40,
            shift: true,
            page: "symbols".into(),
            keys: vec![OskRow {
                keys: vec![key("q", 1), key("w", 2)],
            }],
            error: "too long".into(),
            suggestions: vec![Choice {
                id: "s1".into(),
                label: "abc".into(),
                enabled: true,
                ..Default::default()
            }],
            hint: "Press A".into(),
            pad_grid: vec![OskRow {
                keys: vec![key("1", 1)],
            }],
            side_keys: vec![key("space", 3)],
            type_grid: vec![OskRow {
                keys: vec![key("q", 1)],
            }],
            done_label: "Send".into(),
        }
    }
    fn achievements_words(&self) -> crate::services::AchievementsWords {
        crate::services::AchievementsWords {
            empty_text: "No achievements".into(),
            summary: "3 of 10".into(),
        }
    }
    fn extensions_words(&self) -> crate::services::ExtensionsWords {
        crate::services::ExtensionsWords {
            empty_text: "No extensions".into(),
            ..Default::default()
        }
    }
    fn avatar_words(&self) -> crate::services::AvatarWords {
        let preset = |id: &str, tone: &str| crate::mirror::AvatarPreset {
            id: id.into(),
            label: format!("Figure {id}"),
            tone: tone.into(),
        };
        crate::services::AvatarWords {
            available: true,
            live: true,
            tick: 7,
            revision: 3,
            aspect: 0.5,
            feet: 0.8,
            fill: 0.7,
            source: "mock".into(),
            name: "Mock figure".into(),
            credit: "by nobody".into(),
            presets: vec![preset("p1", "pink"), preset("p2", "blue")],
            own: vec![preset("o1", "pink")],
        }
    }
    fn channels_words(&self) -> crate::services::ChannelsWords {
        let item = |id: &str, n: i32| ChannelItem {
            id: id.into(),
            kind: "game".into(),
            label: format!("Item {id}"),
            enabled: true,
            count: n,
            ..ChannelItem::default()
        };
        crate::services::ChannelsWords {
            list: vec![
                Channel {
                    id: "recent".into(),
                    label: "Recent".into(),
                    kind: "games".into(),
                    items: vec![item("a", 1), item("b", 2)],
                    count: 2,
                    at: 1,
                    count_text: "2 games".into(),
                    ..Channel::default()
                },
                Channel {
                    id: "all".into(),
                    label: "All".into(),
                    kind: "games".into(),
                    items: vec![item("c", 3)],
                    count: 1,
                    count_text: "1 game".into(),
                    ..Channel::default()
                },
            ],
            current: 1,
            start: 1,
        }
    }
    fn decks(&self) -> DecksState {
        DecksState {
            revision: 5,
            items: vec![DeckItem {
                id: "d1".into(),
                over: true,
                ..Default::default()
            }],
            ..Default::default()
        }
    }
    fn params_page(&self) -> crate::services::ParamsPageState {
        crate::services::ParamsPageState {
            aspect: 1.6,
            items: vec![Param {
                key: "p".into(),
                kind: "number".into(),
                num: 2.0,
                ..Default::default()
            }],
            revision: 6,
            preview_id: "id".into(),
            preview_key: "key".into(),
            font_scale: 1.2,
        }
    }
    fn nav_words(&self) -> crate::services::NavWords {
        crate::services::NavWords {
            action: "push".into(),
            stack_depth: 3,
            can_back: true,
            params: "p".into(),
            page: "pg".into(),
            route: "library".into(),
            leaving: "home".into(),
            leaving_params: "lp".into(),
            leaving_page: "lpg".into(),
            previous_route: "home".into(),
            focus_gen: 7,
            layer_params: "lay".into(),
            layer: "menu".into(),
        }
    }
    fn lco_words(&self) -> crate::services::LcoWords {
        crate::services::LcoWords {
            screen_w: 1920.0,
            screen_h: 1080.0,
            scale: 1.0,
            design_height: 1080,
            design_width: 1920,
            api_minor: 23,
            app_version: "1.2.3".into(),
            features: vec!["saves".into(), "modes".into()],
            returning: true,
            starting: true,
            arriving: "in".into(),
            entering: true,
        }
    }
    fn motion_words(&self) -> crate::services::MotionWords {
        crate::services::MotionWords {
            focus_ms: 120,
            move_ms: 180,
            panel_ms: 220,
            page_ms: 320,
            leave_ms: 60,
            stagger_ms: 90,
            hero_ms: 480,
            focus_curve: "linear".into(),
            panel_curve: "swift".into(),
            page_curve: "out-quad".into(),
            scale: 0.5,
            reduced: false,
            idle: true,
        }
    }
    fn system_words(&self) -> crate::services::SystemWords {
        crate::services::SystemWords {
            user_name: "Ada".into(),
            user_initial: "A".into(),
            time_text: "9:41 PM".into(),
            date_text: "Monday, December 8".into(),
            clock_24h: false,
            ..Default::default()
        }
    }
    fn session_words(&self) -> crate::services::SessionWords {
        let g = crate::mirror::RunningInfo {
            key: "g1".into(),
            name: "Game One".into(),
            state: "running".into(),
            can_stop: true,
            ..Default::default()
        };
        crate::services::SessionWords {
            splash: crate::mirror::SplashInfo {
                active: true,
                key: "g1".into(),
                name: "Game One".into(),
                message: "Starting".into(),
                line: "Starting".into(),
                can_cancel: true,
                ..Default::default()
            },
            primary: g.clone(),
            running: vec![g],
            has_running: true,
        }
    }
    fn dialog_words(&self) -> crate::services::DialogWords {
        crate::services::DialogWords {
            open: true,
            spec: crate::mirror::DialogSpec {
                id: "quit".into(),
                kind: "confirm".into(),
                title: "Stop the game?".into(),
                body: "Unsaved progress is lost.".into(),
                buttons: vec!["Stop".into(), "Keep playing".into()],
                danger_index: 0,
                cancel_index: 1,
                progress: 0.5,
                progress_text: "50%".into(),
                ..Default::default()
            },
        }
    }
    fn toasts_words(&self) -> crate::services::ToastsWords {
        crate::services::ToastsWords {
            items: vec![crate::mirror::ToastItem {
                id: "t1".into(),
                text: "Library updated".into(),
                kind: "info".into(),
                ms: 3000,
                serial: 4,
                pinned: true,
                ..Default::default()
            }],
            history: vec![crate::mirror::ToastItem {
                id: "n7".into(),
                head: "Download".into(),
                text: "Alpha.zip finished downloading".into(),
                kind: "download".into(),
                when_text: "5 min ago".into(),
                action: "nav.downloads".into(),
                battery_bars: 2,
                charging: true,
                ..Default::default()
            }],
            unseen: 1,
            quiet: true,
        }
    }
    fn input_words(&self) -> crate::services::InputWords {
        crate::services::InputWords {
            last_device: "pad".into(),
            hints: vec![crate::mirror::Hint {
                glyph: "a".into(),
                label: "Select".into(),
                enabled: true,
                face: "A".into(),
            }],
            pad_family: "playstation".into(),
            glyph_set: "ps".into(),
            pad_connected: true,
            right_stick_x: 0.25,
            right_stick_y: -0.5,
            down: "a".into(),
            pad_battery: 80,
            pad_battery_bars: 3,
            pad_battery_text: "80 %".into(),
            pad_charging: true,
            pad_model: "dualsense".into(),
        }
    }
    fn themes_words(&self) -> crate::services::ThemesWords {
        crate::services::ThemesWords {
            active_id: "nxe".into(),
            active_index: 1,
            active_messages: vec![crate::mirror::Diagnostic {
                level: "warn".into(),
                code: "w1".into(),
                theme_id: "nxe".into(),
                ..Default::default()
            }],
            installed: vec![crate::mirror::ThemeInfo {
                id: "nxe".into(),
                name: "NXE".into(),
                active: true,
                ..Default::default()
            }],
            motion_scale: 0.75,
            motion_scale_text: "75 %".into(),
            font_scale_text: "110 %".into(),
            slots: vec![crate::mirror::DropSlot {
                id: "font".into(),
                kind: "font".into(),
                file: "font.ttf".into(),
                ..Default::default()
            }],
            font_scale: 1.1,
        }
    }
    fn tokens_state(&self) -> crate::services::TokensState {
        use crate::services::TokenValue as T;
        crate::services::TokensState {
            items: vec![
                (
                    "background".into(),
                    T::Colour(slint::Color::from_rgb_u8(0x10, 0x20, 0x30)),
                ),
                ("font".into(), T::Text("Sans".into())),
                ("weight".into(), T::Number(400.0)),
                ("radius".into(), T::Number(12.5)),
                ("lift".into(), T::Number(1.25)),
            ],
        }
    }
}

#[cfg(test)]
#[path = "mock_tests.rs"]
mod tests;
