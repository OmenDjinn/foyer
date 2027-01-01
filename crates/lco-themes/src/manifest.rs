//! `theme.toml`: parse, validate against docs/themes/theme.schema.json, type.
//!
//! Errors carry `theme.toml:line:col` where the TOML parser or the schema pointer can be mapped
//! to a position.

use crate::diag::{Diagnostic, code};
use serde::Deserialize;
use serde_json::Value as Json;
use std::collections::BTreeMap;
use std::path::Path;

pub const SCHEMA_JSON: &str = include_str!("../../../docs/themes/theme.schema.json");

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Screens {
    #[serde(default)]
    pub implemented: Vec<String>,
    #[serde(default)]
    pub optional: Vec<String>,
    /// API 1.2 (spec D65): the `Nav.params` pages of route `categories` this theme draws itself
    #[serde(default)]
    pub params: Vec<String>,
    /// API 1.9: pages of the theme's own that its Home file draws while `Nav.page` has that name
    #[serde(default)]
    pub pages: Vec<String>,
    /// API 1.9: `stay` (default) or `home`: where the console stands when a game has ended
    pub after_game: Option<String>,
}

/// API 1.9, `[overlay]`: the theme's file for the in-game overlay, which finds the theme's `guide/guide-view.slint`
/// from it. The host passes that of the theme that is shown (1.49), else NXE's; without a file the overlay draws its built-in
/// style (`crates/lco-overlay/src/builtin.slint`).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct OverlaySpec {
    /// the entry `.slint` of the overlay, in the theme's folder
    pub file: Option<String>,
    /// 1.49: the host darkens the game behind the guide (the default); `false`: the theme's guide draws its own shade
    pub dim: Option<bool>,
    /// 1.49: the theme's guide draws `GuideMenu.cards`: the hosts make them only for such a theme
    pub cards: Option<bool>,
    /// 1.57: how long the guide takes to go (0 to 400)
    pub close_ms: Option<u32>,
    /// 1.49, `[overlay.pictures]`: how large the guide draws each kind of picture (`card`, `wide`, `tile`, `cover`, `capture`, `ask`, `notice`; 1.53: `foot`; 1.60: `face`), in
    /// pixels of the design: the hosts make them exactly so (`lco_core::guide_pictures`)
    pub pictures: Option<BTreeMap<String, (u32, u32)>>,
    /// 1.60: `ToastItem.picture` over a game is a circle of the size `notice` (the renderer there cuts none): "people" (a message, a
    /// friend) or "all"
    pub round_notice: Option<String>,
}

/// API 1.53, `[guide]`: what the theme wants of the rows of its guide, in the console and over a game
/// (`lco_core::guide_menu::Wishes` reads it). Without the table the rows are as they always were.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct GuideSpec {
    /// `rows` (the default) or `menu`: Sleep, Restart, Shut down and Quit stand in the small menu of one row "Power", the last one
    pub power: Option<String>,
    /// `none` (the default) or `menu`: A on `GuideMenu.foot` opens a small menu for that game
    pub card: Option<String>,
    /// 1.57: `menu` (default, one row "Volume and brightness") or `rows`
    pub levels: Option<String>,
    /// the ids of the rows this guide does not have
    #[serde(default)]
    pub leave_out: Vec<String>,
    /// `[guide.names]`: what this guide calls a row, by its id
    #[serde(default)]
    pub names: BTreeMap<String, String>,
}

/// API 1.54, `[entrance]`: what the screen shows while the console starts again with this theme (another one was chosen on the
/// Themes page, or an update goes in). The host draws it, no code of the theme runs meanwhile. Without the table: Foyer's sign on
/// black.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct EntranceSpec {
    /// the whole screen, `#rrggbb`; black when it is not said
    pub color: Option<String>,
    /// how long it takes to go once the theme has drawn itself behind it (450)
    pub out_ms: Option<u32>,
    /// `[[entrance.picture]]`, from the back to the front, in the middle of the screen
    #[serde(default)]
    pub picture: Vec<EntrancePicture>,
}

/// A picture of the entrance. The unit is that of a screen 1920 x 1080.
#[derive(Debug, Clone, Deserialize)]
pub struct EntrancePicture {
    /// a file of the theme's own folder
    pub file: String,
    /// its height
    pub size: f32,
    /// how much of it comes and goes while it waits, 0 to 1
    #[serde(default)]
    pub breathe: f32,
    /// where it goes in the end; nothing: it goes where it stands
    pub to: Option<EntrancePlace>,
}

/// A place on the screen: where the theme has the same picture.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct EntrancePlace {
    /// how far its middle is from the left edge of the screen
    pub left: Option<f32>,
    /// or from the right one
    pub right: Option<f32>,
    /// how far its middle is below that of the screen
    #[serde(default)]
    pub down: f32,
    /// its height there
    pub size: f32,
}

/// API 1.50, `[covers]`: which covers of the games the theme draws.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct CoversSpec {
    /// `upright` (the default) or `square`: `Game.cover`, `Game.tile` and `MediaSet.cover` are squares then
    pub shape: Option<String>,
}

/// API 1.49, `[gallery]`: the wall of the page "gallery" as the theme draws it. Without the table it has 4 cards across and 2 down.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct GallerySpec {
    /// the cards across: `Gallery.columns`
    pub columns: Option<u32>,
    /// the cards down on one page: `Gallery.rows`
    pub rows: Option<u32>,
    /// how large the picture of a card is drawn, in pixels of the design: the host makes `CaptureItem.thumb` exactly so
    pub picture: Option<(u32, u32)>,
    /// the theme draws `Gallery.latest`: the host fills it only for such a theme
    pub latest: Option<bool>,
}

/// API 1.60, `[friends]`: the theme draws Steam's friends (`Friends`). Without the table there is no way to them, and none is offered.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct FriendsSpec {
    /// so many beside each other on the page "friends": `Friends.columns`; 1 without it
    pub columns: Option<u32>,
    /// the guide has them, too: the rows `nav.friends` and `nav.messages`; on without it
    pub guide: Option<bool>,
    /// 1.63: the guide has the row `nav.messages` beside `nav.friends`; on without it. Off: what waits is said by `nav.friends`
    pub messages: Option<bool>,
    /// it has the page "friends" of the route "home"; on without it. Off: they are always shown in the guide
    pub page: Option<bool>,
    /// over a game the pictures of friends come as circles, `[overlay.pictures] face` large (the renderer there cuts none); off without it
    pub round: Option<bool>,
}

/// API 1.49, `[notices]`: the theme draws `Toasts.history` and the fields a notice has since 1.49. Without the table the host keeps no
/// list, and what comes by itself is told as it always was.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct NoticesSpec {
    /// what comes by itself (a download that ended, a controller, a mod put in its place) is told over a running game too
    pub over_games: Option<bool>,
    /// something the user earned is told (kind "award")
    pub awards: Option<bool>,
    /// 1.57: how long a notice stands over a game; 0 or not said = the host's own times
    pub seconds: Option<u32>,
    /// 1.57: every notice over a game is heard (`toast`, `error`, `award`; a capture when it is taken)
    pub sound: Option<bool>,
}

/// API 1.49, `[settings]`: what the console's settings pages leave out while this theme is shown.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct SettingsSpec {
    /// the keys of the console's own settings that change nothing in this theme ([`crate::vocab::CONSOLE_SETTINGS`])
    #[serde(default)]
    pub without: Vec<String>,
}

/// API 1.9, one `[[slot]]`: a file the user may drop in place of the theme's own.
#[derive(Debug, Clone, Deserialize)]
pub struct SlotSpec {
    pub id: String,
    /// `picture`, `font`, `sound` or `music`
    pub kind: String,
    pub label: Option<String>,
    pub help: Option<String>,
    pub size: Option<String>,
    pub file: Option<String>,
    pub fallback: Option<String>,
}

/// One `[[tip]]` (API 1.8; `picture` is 1.9).
#[derive(Debug, Clone, Deserialize)]
pub struct TipSpec {
    pub id: String,
    pub picture: Option<String>,
}

/// The `Nav.params` pages of route `categories` (spec 6.3, 6.9, 6.10): `organizer:<kind>` and
/// `rules:<id>`. A theme that draws `categories` itself must list both in `[screens] params`.
pub const PARAMS_PAGES: &[&str] = &["organizer", "rules"];

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Features {
    #[serde(default)]
    pub features: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NavRootSpec {
    pub id: String,
    pub label: String,
    pub route: String,
    #[serde(default)]
    pub params: String,
    #[serde(default)]
    pub icon: String,
}

/// The routes the app can open from a `[[nav.roots]]` entry today (the host drops the others from
/// `Nav.roots`; extension roots are not built until phase 4).
pub const NAV_REACHABLE_ROUTES: &[&str] = &[
    "home",
    "library",
    "hidden",
    "categories",
    "search",
    "settings",
    "extensions",
    "theme-picker",
];

#[derive(Debug, Clone, Default, Deserialize)]
pub struct NavSpec {
    #[serde(default)]
    pub roots: Vec<NavRootSpec>,
    #[serde(default = "yes")]
    pub accept_extension_roots: bool,
    /// `lb_rb = "roots"`: LB/RB drive `Nav.roots` (phase 4 spec 6.0, 7.4); anything else, or no
    /// key, drives the tab strip
    #[serde(default)]
    pub lb_rb: String,
}
fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize)]
pub struct ChoiceSpec {
    pub id: String,
    pub label: String,
    /// 1.53: times that stand in for those of `[motion]` while this option of a select is chosen (`page_ms`, `leave_ms` ...)
    #[serde(default)]
    pub motion: BTreeMap<String, i64>,
    /// 1.57: what it says stands in for what `[entrance]` says while this option of a select is chosen
    pub entrance: Option<EntranceSpec>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ParamSpec {
    pub key: String,
    pub label: String,
    pub kind: String,
    pub default: Json,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: Option<f64>,
    pub unit: Option<String>,
    #[serde(default)]
    pub options: Vec<ChoiceSpec>,
    pub target: Option<String>,
    pub section: Option<String>,
    pub help: Option<String>,
    pub when: Option<String>,
    /// 1.57: of a toggle: what it says stands in for what `[entrance]` says while the toggle is on
    pub entrance: Option<EntranceSpec>,
    /// 1.57: it stands at the top of its page of the settings, a switch too (these stand under the choices otherwise)
    #[serde(default)]
    pub first: bool,
}

impl ParamSpec {
    pub fn target(&self) -> &str {
        self.target.as_deref().unwrap_or(&self.key)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct VariantSpec {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub params: BTreeMap<String, Json>,
    #[serde(default)]
    pub default: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PaletteSpec {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub values: BTreeMap<String, Json>,
    pub file: Option<String>,
    #[serde(default)]
    pub default: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FontSpec {
    pub family: String,
    pub file: String,
    pub license: String,
    pub spdx: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub api: String,
    pub min_app: Option<String>,
    pub entry: String,
    pub extends: Option<String>,
    #[serde(default)]
    pub authors: Vec<String>,
    pub summary: Option<String>,
    pub license: Option<String>,
    pub preview: Option<String>,
    /// kept, but the Themes pages do not offer it (unless it is the running theme)
    #[serde(default)]
    pub shelved: bool,
    pub screens: Screens,
    pub nav: Option<NavSpec>,
    pub requires: Option<Features>,
    pub optional: Option<Features>,
    #[serde(default)]
    pub param: Vec<ParamSpec>,
    #[serde(default)]
    pub variant: Vec<VariantSpec>,
    #[serde(default)]
    pub palette: Vec<PaletteSpec>,
    #[serde(default)]
    pub font_scales: Vec<f64>,
    #[serde(default)]
    pub font: Vec<FontSpec>,
    #[serde(default)]
    pub assets: BTreeMap<String, String>,
    /// `[sounds]`: a UI slot -> a sound file of the theme (phase 6a: read by the host and the checker)
    #[serde(default)]
    pub sounds: BTreeMap<String, String>,
    /// `[audio]`: music per route and the built-in sound preset (phase 6a)
    #[serde(default)]
    pub audio: AudioSpec,
    /// `[design]` (only `aspects` is read: `Params.aspect`, API 1.4)
    #[serde(default)]
    pub design: DesignSpec,
    /// `[overlay]` (API 1.9)
    pub overlay: Option<OverlaySpec>,
    /// `[guide]` (API 1.53)
    pub guide: Option<GuideSpec>,
    /// `[covers]` (API 1.50)
    pub covers: Option<CoversSpec>,
    /// `[entrance]` (API 1.54)
    pub entrance: Option<EntranceSpec>,
    /// 1.53, `[pictures]`: how large the pages draw the pictures the host makes for one place: `last`, `side`; 1.56: `front`
    pub pictures: Option<BTreeMap<String, (u32, u32)>>,
    /// `[gallery]` (API 1.49)
    pub gallery: Option<GallerySpec>,
    /// `[friends]` (API 1.60)
    pub friends: Option<FriendsSpec>,
    /// `[notices]` (API 1.49)
    pub notices: Option<NoticesSpec>,
    /// `[settings]` (API 1.49)
    #[serde(default)]
    pub settings: SettingsSpec,
    /// `[[slot]]` (API 1.9)
    #[serde(default)]
    pub slot: Vec<SlotSpec>,
    /// `[[tip]]` (API 1.8; `picture` 1.9)
    #[serde(default)]
    pub tip: Vec<TipSpec>,
    /// `[tokens]` (API 1.9): token name -> value, as written
    #[serde(default)]
    pub tokens: BTreeMap<String, Json>,
    #[serde(skip)]
    pub raw: Json,
}

/// `[audio]` of theme.toml (docs/themes/theme.schema.json).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct AudioSpec {
    /// a route id, or `default` for every other route -> a file or a folder of the theme, or "" for silence there (1.49)
    #[serde(default)]
    pub music: BTreeMap<String, String>,
    pub shuffle: Option<bool>,
    pub volume: Option<f64>,
    pub duck_to: Option<f64>,
    pub fade_in_ms: Option<u64>,
    pub fade_out_ms: Option<u64>,
    /// `none`, `pop`, `soft`, `tick` or `chime` (the schema refuses anything else)
    pub ui_synth: Option<String>,
    /// 1.49: on its page each game keeps one file of a folder of `music`, the same one every time
    pub one_each: Option<bool>,
    /// 1.49: a new piece comes in while the one before it goes out, both over `fade_in_ms`
    pub crossfade: Option<bool>,
}

/// `[design]` of theme.toml.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct DesignSpec {
    /// declared ratios (`16:9`, `21:9`, `16:10`, `4:3`, `32:9`)
    #[serde(default)]
    pub aspects: Vec<String>,
}

/// The ratio of a `design.aspects` entry (`21:9` -> 2.333).
pub fn aspect_ratio(s: &str) -> Option<f32> {
    let (w, h) = s.split_once(':')?;
    let (w, h): (f32, f32) = (w.trim().parse().ok()?, h.trim().parse().ok()?);
    (w > 0.0 && h > 0.0).then_some(w / h)
}

/// `Params.aspect` (API 1.4; the rule of ES-DE `ThemeData.cpp` 748-772, MIT, no code): the declared
/// ratio nearest to the window's, given as the declared value itself (a 1366x768 window on a 16:9
/// theme reads 1.7778, not 1.7786); the window's own ratio when the theme declares none.
pub fn nearest_aspect(width: f32, height: f32, aspects: &[String]) -> f32 {
    let win = if height > 0.0 {
        width / height
    } else {
        16.0 / 9.0
    };
    aspects
        .iter()
        .filter_map(|a| aspect_ratio(a))
        .min_by(|a, b| (a - win).abs().total_cmp(&(b - win).abs()))
        .unwrap_or(win)
}

impl Manifest {
    /// `(major, minor)` of the declared `api`; the schema guarantees the shape.
    pub fn api_version(&self) -> (u32, u32) {
        let mut it = self.api.split('.').map(|x| x.parse().unwrap_or(0));
        (it.next().unwrap_or(0), it.next().unwrap_or(0))
    }

    /// Spec D65, 7.3: this theme says its `categories` screen draws the organizer pages and the
    /// rule editor: it declares api 1.2 or newer and lists both pages in `[screens] params`. A
    /// 1.2 theme without the key is treated like a 1.1 theme for those pages.
    pub fn declares_params_pages(&self) -> bool {
        self.api_version() >= (1, 2)
            && PARAMS_PAGES
                .iter()
                .all(|p| self.screens.params.iter().any(|x| x == p))
    }

    /// `[entrance]` with what the chosen options of the selects and the toggles that are on say in its place (1.57). `kept`: what the
    /// user has chosen for the setting with that key, when it is not as delivered.
    pub fn entrance_with(&self, kept: impl Fn(&str) -> Option<String>) -> Option<EntranceSpec> {
        let mut e = self.entrance.clone()?;
        for p in &self.param {
            let own = match p.kind.as_str() {
                "select" if p.options.iter().any(|o| o.entrance.is_some()) => {
                    let id = kept(&p.key)
                        .filter(|k| p.options.iter().any(|o| o.id == *k))
                        .or_else(|| p.default.as_str().map(String::from));
                    let o = p.options.iter().find(|o| Some(&o.id) == id.as_ref());
                    o.and_then(|o| o.entrance.clone())
                }
                "toggle" if p.entrance.is_some() => {
                    let on = kept(&p.key).map(|k| k == "true");
                    let on = on.or(p.default.as_bool()).unwrap_or(false);
                    p.entrance.clone().filter(|_| on)
                }
                _ => None,
            };
            if let Some(o) = own {
                e.color = o.color.or(e.color);
                e.out_ms = o.out_ms.or(e.out_ms);
                if !o.picture.is_empty() {
                    e.picture = o.picture;
                }
            }
        }
        Some(e)
    }

    /// The `[confirm]` table as written (its JSON form), `None` when the theme has none.
    pub fn confirm_table(&self) -> Option<&Json> {
        self.raw.get("confirm")
    }

    /// The style of the app's confirmation window from this theme's `[confirm]` table (spec 4.4
    /// "Style", D67): see [`confirm_style`].
    pub fn confirm_style(&self) -> (ConfirmStyle, Vec<String>) {
        confirm_style(self.confirm_table())
    }
}

/// The colours and sizes of the app's confirmation window (`[confirm]` of theme.toml, spec 4.4
/// "Style", D67). The window is drawn by the app, never by the theme; a theme only styles it.
/// The one reading of the table (spec 12.1): `crates/lco-themes/src/host.rs` re-exports these
/// (M4 ui merge), and the theme manager hands the style to the host at every theme load.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConfirmStyle {
    pub background: slint::Color,
    pub text: slint::Color,
    pub accent: slint::Color,
    pub danger: slint::Color,
    /// corner radius at 1080p, px
    pub radius: f32,
    /// body text size at 1080p, px
    pub font_size: f32,
}

/// `Lco.min-text()` at the 1080-pixel design height the window scales from (1080 / 50).
pub const CONFIRM_MIN_TEXT_PX: f32 = 21.6;
pub const CONFIRM_MAX_TEXT_PX: f32 = 40.0;
pub const CONFIRM_MAX_RADIUS_PX: f32 = 24.0;

impl ConfirmStyle {
    /// The built-in palette: the safe screen's colours (`crates/lco-themes/ui/host.slint`).
    pub fn built_in() -> ConfirmStyle {
        ConfirmStyle {
            background: slint::Color::from_rgb_u8(0x1b, 0x1d, 0x28),
            text: slint::Color::from_rgb_u8(0xf8, 0xf8, 0xf2),
            accent: slint::Color::from_rgb_u8(0xbd, 0x93, 0xf9),
            danger: slint::Color::from_rgb_u8(0xff, 0x55, 0x55),
            radius: 12.0,
            font_size: 22.0,
        }
    }
}

/// `#rrggbb` or `#rrggbbaa`; a colour that is not opaque is refused (the window must be readable
/// over any theme).
fn hex_color(v: &Json) -> Result<slint::Color, String> {
    let s = v.as_str().ok_or("not a string")?;
    let h = s.strip_prefix('#').ok_or("no #")?;
    if !(h.len() == 6 || h.len() == 8) || !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(format!("{s:?} is not #rrggbb"));
    }
    let byte = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(0);
    if h.len() == 8 && byte(6) != 0xff {
        return Err(format!("{s:?} is not opaque"));
    }
    Ok(slint::Color::from_rgb_u8(byte(0), byte(2), byte(4)))
}

/// WCAG relative luminance of an opaque colour.
fn luminance(c: slint::Color) -> f64 {
    let ch = |v: u8| {
        let v = f64::from(v) / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(c.red()) + 0.7152 * ch(c.green()) + 0.0722 * ch(c.blue())
}

/// WCAG contrast ratio of two colours (1 to 21).
pub fn contrast(a: slint::Color, b: slint::Color) -> f64 {
    let (x, y) = (luminance(a), luminance(b));
    let (hi, lo) = if x > y { (x, y) } else { (y, x) };
    (hi + 0.05) / (lo + 0.05)
}

/// The window's style from a theme's `[confirm]` table (the manifest's JSON form; `None` when the
/// theme has none), read once at theme load (spec 4.4, D67). The colours are used only when all
/// four are given and pass the checks: text on background at least 4.5, `danger` not equal to
/// `accent`, and the focused button (`accent`, or `danger` for a destructive action) against an
/// unfocused one (drawn in `background`) at least 3; otherwise the built-in palette is used.
/// `font-size` is clamped to `CONFIRM_MIN_TEXT_PX..=40` and `radius` to `0..=24`. The second value
/// lists why something was not used as written (empty when all was used); the theme load logs
/// it as one line ([`confirm_note`]).
pub fn confirm_style(table: Option<&Json>) -> (ConfirmStyle, Vec<String>) {
    let mut s = ConfirmStyle::built_in();
    let mut why = Vec::new();
    let Some(t) = table else {
        return (s, why);
    };
    let colour = |k: &str| t.get(k).map(hex_color);
    let colours = (
        colour("background"),
        colour("text"),
        colour("accent"),
        colour("danger"),
    );
    match colours {
        (None, None, None, None) => {}
        (Some(Ok(bg)), Some(Ok(text)), Some(Ok(accent)), Some(Ok(danger))) => {
            let mut bad = Vec::new();
            let c = contrast(text, bg);
            if c < 4.5 {
                bad.push(format!("text on background has contrast {c:.2}, under 4.5"));
            }
            if danger == accent {
                bad.push("danger equals accent".to_string());
            }
            for (name, fill) in [("accent", accent), ("danger", danger)] {
                let c = contrast(fill, bg);
                if c < 3.0 {
                    bad.push(format!(
                        "a focused {name} button against an unfocused one has contrast {c:.2}, under 3"
                    ));
                }
            }
            if bad.is_empty() {
                s.background = bg;
                s.text = text;
                s.accent = accent;
                s.danger = danger;
            } else {
                why.extend(bad);
            }
        }
        (bg, text, accent, danger) => {
            let mut parts = Vec::new();
            for (name, v) in [
                ("background", bg),
                ("text", text),
                ("accent", accent),
                ("danger", danger),
            ] {
                match v {
                    None => parts.push(format!("{name} is missing")),
                    Some(Err(e)) => parts.push(format!("{name}: {e}")),
                    Some(Ok(_)) => {}
                }
            }
            why.push(parts.join(", "));
        }
    }
    if !why.is_empty() {
        why.insert(
            0,
            "[confirm] colours not used, the built-in palette is".into(),
        );
    }
    if let Some(v) = t.get("font-size") {
        match v.as_f64() {
            Some(px) if px.is_finite() => {
                let c = (px as f32).clamp(CONFIRM_MIN_TEXT_PX, CONFIRM_MAX_TEXT_PX);
                if (c - px as f32).abs() > f32::EPSILON {
                    why.push(format!("[confirm] font-size {px} clamped to {c}"));
                }
                s.font_size = c;
            }
            _ => why.push("[confirm] font-size is not a number".into()),
        }
    }
    if let Some(v) = t.get("radius") {
        match v.as_f64() {
            Some(px) if px.is_finite() => {
                let c = (px as f32).clamp(0.0, CONFIRM_MAX_RADIUS_PX);
                if (c - px as f32).abs() > f32::EPSILON {
                    why.push(format!("[confirm] radius {px} clamped to {c}"));
                }
                s.radius = c;
            }
            _ => why.push("[confirm] radius is not a number".into()),
        }
    }
    (s, why)
}

/// The one log line for a `[confirm]` table that was not used as written (spec 10.4
/// `theme_confirm_palette_contrast`: "replaced by the built-in palette and one log line").
pub fn confirm_note(theme_id: &str, why: &[String]) -> Option<String> {
    (!why.is_empty()).then(|| format!("theme {theme_id}: {}", why.join("; ")))
}

pub struct Parsed {
    pub manifest: Option<Manifest>,
    pub diags: Vec<Diagnostic>,
}

/// 1-based line and column of a byte offset.
pub fn line_col(text: &str, offset: usize) -> (u32, u32) {
    let offset = offset.min(text.len());
    let before = &text[..offset];
    let line = before.matches('\n').count() as u32 + 1;
    let col = before
        .rsplit('\n')
        .next()
        .map(|l| l.chars().count())
        .unwrap_or(0) as u32
        + 1;
    (line, col)
}

fn index_spans(text: &str) -> BTreeMap<String, usize> {
    use toml::de::{DeTable, DeValue};
    fn walk(prefix: &str, v: &toml::Spanned<DeValue<'_>>, out: &mut BTreeMap<String, usize>) {
        out.insert(prefix.to_string(), v.span().start);
        match v.get_ref() {
            DeValue::Table(t) => {
                for (k, child) in t.iter() {
                    walk(&format!("{prefix}/{}", k.get_ref()), child, out);
                }
            }
            DeValue::Array(a) => {
                for (i, child) in a.iter().enumerate() {
                    walk(&format!("{prefix}/{i}"), child, out);
                }
            }
            _ => {}
        }
    }
    let mut out = BTreeMap::new();
    if let Ok(doc) = DeTable::parse(text)
        && let Some(t) = Some(doc.get_ref())
    {
        for (k, child) in t.iter() {
            walk(&format!("/{}", k.get_ref()), child, &mut out);
        }
    }
    out
}

fn validator() -> &'static jsonschema::Validator {
    use std::sync::OnceLock;
    static V: OnceLock<jsonschema::Validator> = OnceLock::new();
    V.get_or_init(|| {
        let schema: Json =
            serde_json::from_str(SCHEMA_JSON).expect("theme.schema.json is valid JSON");
        jsonschema::validator_for(&schema).expect("theme.schema.json is a valid schema")
    })
}

/// Top-level keys the schema knows (anything else gets an `unknown-key` info).
fn known_top_keys() -> Vec<String> {
    let schema: Json = serde_json::from_str(SCHEMA_JSON).unwrap();
    schema["properties"]
        .as_object()
        .map(|o| o.keys().cloned().collect())
        .unwrap_or_default()
}

/// Keys inside tables that the schema describes with `properties` but does not otherwise accept
/// (a typo in `[nav]` or `[[nav.roots]]`), as JSON pointers. Maps that take any key (palette
/// values, variant params) have no `properties` and are never listed.
fn unknown_nested_keys(schema: &Json, node: &Json, value: &Json, ptr: &str, out: &mut Vec<String>) {
    let resolve = |n: &'_ Json| -> Json {
        let mut cur = n.clone();
        for _ in 0..8 {
            let Some(r) = cur.get("$ref").and_then(|r| r.as_str()) else {
                break;
            };
            match schema.pointer(r.trim_start_matches('#')) {
                Some(t) => cur = t.clone(),
                None => break,
            }
        }
        cur
    };
    let node = resolve(node);
    match value {
        Json::Object(o) => {
            let Some(props) = node.get("properties").and_then(|p| p.as_object()) else {
                return;
            };
            let free = node
                .get("additionalProperties")
                .is_some_and(|a| a.is_object() || a == &Json::Bool(true));
            for (k, v) in o {
                let child = format!("{ptr}/{k}");
                match props.get(k) {
                    Some(sub) => unknown_nested_keys(schema, sub, v, &child, out),
                    None if !free => out.push(child),
                    None => {}
                }
            }
        }
        Json::Array(a) => {
            if let Some(items) = node.get("items") {
                for (i, v) in a.iter().enumerate() {
                    unknown_nested_keys(schema, items, v, &format!("{ptr}/{i}"), out);
                }
            }
        }
        _ => {}
    }
}

/// Largest `theme.toml` that is read (a manifest of a few hundred parameters is far smaller).
pub const MAX_MANIFEST_BYTES: u64 = 256 * 1024;

/// Read and check `<dir>/theme.toml`. `folder_id` is the folder name, for the `id-mismatch` warning.
/// `shelved = true` in the theme's theme.toml: kept, but no Themes page offers it. A manifest that
/// does not load is not shelved (the picker shows it with its errors).
pub fn is_shelved(dir: &Path, folder_id: &str) -> bool {
    load(dir, folder_id).manifest.is_some_and(|m| m.shelved)
}

pub fn load(dir: &Path, folder_id: &str) -> Parsed {
    let path = dir.join("theme.toml");
    let tid = folder_id;
    if let Ok(m) = std::fs::metadata(&path)
        && m.len() > MAX_MANIFEST_BYTES
    {
        return Parsed {
            manifest: None,
            diags: vec![Diagnostic::error(
                code::MANIFEST_INVALID,
                tid,
                format!(
                    "theme.toml is {} KB; the limit is {} KB",
                    m.len() / 1024,
                    MAX_MANIFEST_BYTES / 1024
                ),
            )],
        };
    }
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Parsed {
            manifest: None,
            diags: vec![Diagnostic::error(
                code::MANIFEST_MISSING,
                tid,
                format!("theme.toml not found in {}", dir.display()),
            )],
        };
    };
    parse_text(&text, tid, folder_id)
}

pub fn parse_text(text: &str, tid: &str, folder_id: &str) -> Parsed {
    let mut diags = vec![];
    let file = "theme.toml";
    let table: toml::Table = match toml::from_str(text) {
        Ok(t) => t,
        Err(e) => {
            let (l, c) = e.span().map(|s| line_col(text, s.start)).unwrap_or((1, 1));
            diags.push(
                Diagnostic::error(code::MANIFEST_PARSE, tid, e.message().to_string())
                    .at(file, l, c),
            );
            return Parsed {
                manifest: None,
                diags,
            };
        }
    };
    let json = serde_json::to_value(&table).unwrap_or(Json::Null);
    let spans = index_spans(text);
    let locate = |ptr: &str| -> (u32, u32) {
        let mut p = ptr.to_string();
        loop {
            if let Some(o) = spans.get(&p) {
                return line_col(text, *o);
            }
            match p.rfind('/') {
                Some(i) if i > 0 => p.truncate(i),
                _ => return (1, 1),
            }
        }
    };
    let mut bad = false;
    for e in validator().iter_errors(&json) {
        let ptr = e.instance_path().to_string();
        let (l, c) = locate(&ptr);
        let shown = if ptr.is_empty() { "/".to_string() } else { ptr };
        diags.push(
            Diagnostic::error(code::MANIFEST_INVALID, tid, format!("{shown}: {e}")).at(file, l, c),
        );
        bad = true;
    }
    if bad {
        return Parsed {
            manifest: None,
            diags,
        };
    }
    let mut m: Manifest = match serde_json::from_value(json.clone()) {
        Ok(m) => m,
        Err(e) => {
            diags
                .push(Diagnostic::error(code::MANIFEST_INVALID, tid, e.to_string()).at(file, 1, 1));
            return Parsed {
                manifest: None,
                diags,
            };
        }
    };
    m.raw = json.clone();
    // the schema pattern cannot say "no double or trailing dash" in one expression
    for (what, v) in [
        ("id", Some(m.id.as_str())),
        ("extends", m.extends.as_deref()),
    ] {
        if let Some(v) = v
            && (v.contains("--") || v.ends_with('-'))
        {
            diags.push(
                Diagnostic::error(
                    code::MANIFEST_INVALID,
                    &m.id,
                    format!("/{what}: '{v}' must not contain '--' or end with '-'"),
                )
                .at(file, 1, 1),
            );
            return Parsed {
                manifest: None,
                diags,
            };
        }
    }
    if m.id != folder_id && !folder_id.is_empty() {
        diags.push(
            Diagnostic::warning(
                code::ID_MISMATCH,
                &m.id,
                format!(
                    "folder name '{folder_id}' does not match id '{}'; the id is used",
                    m.id
                ),
            )
            .at(file, 1, 1),
        );
    }
    if let Some(n) = &m.nav {
        for r in &n.roots {
            if !NAV_REACHABLE_ROUTES.contains(&r.route.as_str()) {
                diags.push(
                    Diagnostic::warning(
                        code::NAV_ROOT_UNREACHABLE,
                        &m.id,
                        format!(
                            "nav root '{}': the app cannot open the route '{}' yet, so the root is not shown",
                            r.id, r.route
                        ),
                    )
                    .at(file, 1, 1),
                );
            }
        }
    }
    // [confirm] (spec 4.4, D67): what the app will not use as written, so the author sees it
    let (_, why) = m.confirm_style();
    if let Some(line) = confirm_note(&m.id, &why) {
        let (l, c) = locate("/confirm");
        diags.push(Diagnostic::warning(code::CONFIRM_STYLE, &m.id, line).at(file, l, c));
    }
    let known = known_top_keys();
    if let Some(o) = json.as_object() {
        for k in o.keys() {
            // table arrays are spelled `param`, `variant`, ... in the schema; a few host-read tables too
            if !known.contains(k) {
                let (l, c) = locate(&format!("/{k}"));
                diags.push(
                    Diagnostic::info(
                        code::UNKNOWN_KEY,
                        &m.id,
                        format!("unknown key '{k}' ignored"),
                    )
                    .at(file, l, c),
                );
            }
        }
    }
    // typos inside tables ([nav], [[nav.roots]], [screens], ...): info, and `--strict` fails on it
    let schema: Json = serde_json::from_str(SCHEMA_JSON).unwrap_or(Json::Null);
    let mut nested = vec![];
    if let Some(o) = json.as_object() {
        for (k, v) in o {
            if let Some(sub) = schema.get("properties").and_then(|p| p.get(k)) {
                unknown_nested_keys(&schema, sub, v, &format!("/{k}"), &mut nested);
            }
        }
    }
    for ptr in nested {
        let (l, c) = locate(&ptr);
        diags.push(
            Diagnostic::info(
                code::UNKNOWN_KEY,
                &m.id,
                format!(
                    "unknown key '{}' ignored",
                    ptr.trim_start_matches('/').replace('/', ".")
                ),
            )
            .at(file, l, c),
        );
    }
    Parsed {
        manifest: Some(m),
        diags,
    }
}
