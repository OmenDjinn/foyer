// SPDX-License-Identifier: GPL-3.0-only
//! The shell family of the typed layer (E3-5b.2b): the small globals Live puts all through a run. Part 1: `Nav` and `Lco`;
//! part 2: `Motion`, `System`, `Session`, `Dialog` and `Toasts`; part 3: `Input`, `Themes` and `Tokens`.
//!
//! A put whose value is not the shape the member has (a Bool for `Nav.stack-depth`) is NOT taken (`part_of` returns `None`):
//! the put goes the string way and is counted, instead of becoming a default and being called taken (E3-5b.2b review fix F1).
//! Like `page.rs`: one put of Live is one `Part` (the member in its typed value), applied to the held state and sent alone
//! (`lco_api::shell_family::push_*_part`). A page move therefore sends the members Live puts, in the order Live puts them,
//! each once. `Nav.zone` (`in-out`, the theme writes it) is only read by Live, never put: it is not here.

use super::*;
use lco_api::mirror::{
    Diagnostic, DialogSpec, DropSlot, Hint, RunningInfo, SplashInfo, ThemeInfo, ToastItem,
};
use lco_api::shell_family::*;

/// What the typed layer holds of the family.
#[derive(Default)]
pub(super) struct ShellHeld {
    pub(super) nav: NavWords,
    pub(super) lco: LcoWords,
    pub(super) motion: MotionWords,
    pub(super) system: SystemWords,
    pub(super) session: SessionWords,
    pub(super) dialog: DialogWords,
    pub(super) toasts: ToastsWords,
    pub(super) input: InputWords,
    pub(super) themes: ThemesWords,
    pub(super) tokens: TokensState,
}

/// One member of the family.
#[derive(Clone)]
pub(super) enum Part {
    Nav(NavPart),
    Lco(LcoPart),
    Motion(MotionPart),
    System(SystemPart),
    Session(SessionPart),
    Dialog(DialogPart),
    Toasts(ToastsPart),
    Input(InputPart),
    Themes(ThemesPart),
    Tokens(TokenPart),
}

impl Part {
    /// The part into the held state.
    pub(super) fn apply(&self, h: &mut ShellHeld) {
        match self {
            Part::Nav(p) => p.apply(&mut h.nav),
            Part::Lco(p) => p.apply(&mut h.lco),
            Part::Motion(p) => p.apply(&mut h.motion),
            Part::System(p) => p.apply(&mut h.system),
            Part::Session(p) => p.apply(&mut h.session),
            Part::Dialog(p) => p.apply(&mut h.dialog),
            Part::Toasts(p) => p.apply(&mut h.toasts),
            Part::Input(p) => p.apply(&mut h.input),
            Part::Themes(p) => p.apply(&mut h.themes),
            Part::Tokens(p) => p.apply(&mut h.tokens),
        }
    }
}

/// The part into the host: one send.
pub(super) fn send(h: &mut ApiHost, p: &Part) {
    match p {
        Part::Nav(p) => push_nav_part(h, p),
        Part::Lco(p) => push_lco_part(h, p),
        Part::Motion(p) => push_motion_part(h, p),
        Part::System(p) => push_system_part(h, p),
        Part::Session(p) => push_session_part(h, p),
        Part::Dialog(p) => push_dialog_part(h, p),
        Part::Toasts(p) => push_toasts_part(h, p),
        Part::Input(p) => push_input_part(h, p),
        Part::Themes(p) => push_themes_part(h, p),
        Part::Tokens(p) => push_token_part(h, p),
    }
}

/// The globals of the family.
pub(super) fn is_shell(g: &str) -> bool {
    matches!(
        g,
        "Nav"
            | "Lco"
            | "Motion"
            | "System"
            | "Session"
            | "Dialog"
            | "Toasts"
            | "Input"
            | "Themes"
            | "Tokens"
    )
}

/// What Live reads back of the family after a put (`Live::get`): the typed copy as a value, because a send held in `pending`
/// is not on the instance yet. `None`: not a member read this way: ask the instance.
pub(super) fn readback(h: &ShellHeld, g: &str, p: &str) -> Option<Value> {
    use lco_api::value::ToValue;
    Some(match (g, p) {
        ("Motion", "idle") => h.motion.idle.to_value(),
        ("Motion", "scale") => h.motion.scale.to_value(),
        ("Motion", "reduced") => h.motion.reduced.to_value(),
        ("System", "time-text") => h.system.time_text.to_value(),
        ("System", "date-text") => h.system.date_text.to_value(),
        ("Session", "splash") => h.session.splash.to_value(),
        ("Session", "primary") => h.session.primary.to_value(),
        ("Session", "has-running") => h.session.has_running.to_value(),
        ("Dialog", "spec") => h.dialog.spec.to_value(),
        ("Toasts", "items") => h.toasts.items.to_value(),
        ("Toasts", "history") => h.toasts.history.to_value(),
        ("Toasts", "unseen") => h.toasts.unseen.to_value(),
        ("Toasts", "quiet") => h.toasts.quiet.to_value(),
        // part 3: `Live::px()` reads the screen and the design size back (review fix F2)
        ("Lco", "screen-w") => h.lco.screen_w.to_value(),
        ("Lco", "screen-h") => h.lco.screen_h.to_value(),
        ("Lco", "design-width") => h.lco.design_width.to_value(),
        ("Lco", "design-height") => h.lco.design_height.to_value(),
        // the pad family and the hints (`hint_faces` re-reads the rows) and the movement scale a step starts from
        ("Input", "pad-family") => h.input.pad_family.to_value(),
        ("Input", "hints") => h.input.hints.to_value(),
        ("Themes", "motion-scale") => h.themes.motion_scale.to_value(),
        ("Themes", "font-scale") => h.themes.font_scale.to_value(),
        _ => return None,
    })
}

fn splash_of(r: &Value) -> SplashInfo {
    SplashInfo {
        active: fl(r, "active"),
        key: tx(r, "key"),
        name: tx(r, "name"),
        art: img(field(r, "art")),
        has_art: fl(r, "has-art"),
        logo: img(field(r, "logo")),
        has_logo: fl(r, "has-logo"),
        status: tx(r, "status"),
        elapsed_s: int_of(r, "elapsed-s"),
        slow: fl(r, "slow"),
        failed: fl(r, "failed"),
        message: tx(r, "message"),
        can_cancel: fl(r, "can-cancel"),
        line: tx(r, "line"),
    }
}
fn running_of(r: &Value) -> RunningInfo {
    RunningInfo {
        key: tx(r, "key"),
        name: tx(r, "name"),
        tile: img(field(r, "tile")),
        state: tx(r, "state"),
        uptime_text: tx(r, "uptime-text"),
        can_stop: fl(r, "can-stop"),
        steam: fl(r, "steam"),
        tile_generated: fl(r, "tile-generated"),
    }
}
fn dialog_spec_of(r: &Value) -> DialogSpec {
    DialogSpec {
        id: tx(r, "id"),
        kind: tx(r, "kind"),
        title: tx(r, "title"),
        body: tx(r, "body"),
        buttons: words_of(&field(r, "buttons")),
        default_index: int_of(r, "default-index"),
        danger_index: int_of(r, "danger-index"),
        cancel_index: int_of(r, "cancel-index"),
        progress: num(&field(r, "progress")) as f32,
        subject_name: tx(r, "subject-name"),
        subject_picture: img(field(r, "subject-picture")),
        subject_has_picture: fl(r, "subject-has-picture"),
        subject_initial: tx(r, "subject-initial"),
        subject_kind: tx(r, "subject-kind"),
        confirm: fl(r, "confirm"),
        progress_text: tx(r, "progress-text"),
        choices: choices_of(&field(r, "choices")),
        choices_short: fl(r, "choices-short"),
        tick_text: tx(r, "tick-text"),
        tick_note: tx(r, "tick-note"),
        ticked: fl(r, "ticked"),
    }
}
fn toast_of(r: &Value) -> ToastItem {
    ToastItem {
        id: tx(r, "id"),
        text: tx(r, "text"),
        icon: tx(r, "icon"),
        kind: tx(r, "kind"),
        ms: int_of(r, "ms"),
        progress: num(&field(r, "progress")) as f32,
        action_label: tx(r, "action-label"),
        shown: tx(r, "shown"),
        serial: int_of(r, "serial"),
        pinned: fl(r, "pinned"),
        head: tx(r, "head"),
        picture: img(field(r, "picture")),
        has_picture: fl(r, "has-picture"),
        when_text: tx(r, "when-text"),
        action: tx(r, "action"),
        key: tx(r, "key"),
        battery_bars: int_of(r, "battery-bars"),
        charging: fl(r, "charging"),
    }
}

// The shape checks of the converters (F1): a value that is not the member's shape is `None`, so `take` is false and the put
// goes the string way (and is counted) instead of becoming a default.
pub(super) fn s(v: &Value) -> Option<String> {
    matches!(v, Value::String(_)).then(|| text(v))
}
pub(super) fn i(v: &Value) -> Option<i32> {
    matches!(v, Value::Number(_)).then(|| num(v) as i32)
}
pub(super) fn x(v: &Value) -> Option<f32> {
    matches!(v, Value::Number(_)).then(|| num(v) as f32)
}
fn d(v: &Value) -> Option<f64> {
    matches!(v, Value::Number(_)).then(|| num(v))
}
pub(super) fn b(v: &Value) -> Option<bool> {
    matches!(v, Value::Bool(_)).then(|| flag(v.clone()))
}
/// The rows of a list value, each through `f`; a value that is no list is `None`.
pub(super) fn list<T>(v: &Value, f: impl Fn(&Value) -> T) -> Option<Vec<T>> {
    matches!(v, Value::Model(_)).then(|| super::super::forms::items_of(v).iter().map(f).collect())
}
/// A struct value as it is, or `None`.
pub(super) fn st(v: &Value) -> Option<&Value> {
    matches!(v, Value::Struct(_)).then_some(v)
}

pub(super) fn hint_of(r: &Value) -> Hint {
    Hint {
        glyph: tx(r, "glyph"),
        label: tx(r, "label"),
        enabled: fl(r, "enabled"),
        face: tx(r, "face"),
    }
}
fn diagnostic_of(r: &Value) -> Diagnostic {
    Diagnostic {
        level: tx(r, "level"),
        code: tx(r, "code"),
        theme_id: tx(r, "theme-id"),
        file: tx(r, "file"),
        line: int_of(r, "line"),
        column: int_of(r, "column"),
        message: tx(r, "message"),
        line_text: tx(r, "line-text"),
    }
}
fn theme_of(r: &Value) -> ThemeInfo {
    ThemeInfo {
        id: tx(r, "id"),
        name: tx(r, "name"),
        author: tx(r, "author"),
        version: tx(r, "version"),
        summary: tx(r, "summary"),
        license: tx(r, "license"),
        preview: img(field(r, "preview")),
        has_preview: fl(r, "has-preview"),
        status: tx(r, "status"),
        problems: int_of(r, "problems"),
        user: fl(r, "user"),
        active: fl(r, "active"),
        extends: tx(r, "extends"),
        variants: super::super::forms::items_of(&field(r, "variants"))
            .iter()
            .map(choice_of)
            .collect(),
        palettes: super::super::forms::items_of(&field(r, "palettes"))
            .iter()
            .map(choice_of)
            .collect(),
        has_params: fl(r, "has-params"),
    }
}
fn slot_of(r: &Value) -> DropSlot {
    DropSlot {
        id: tx(r, "id"),
        kind: tx(r, "kind"),
        label: tx(r, "label"),
        help: tx(r, "help"),
        size: tx(r, "size"),
        state: tx(r, "state"),
        file: tx(r, "file"),
    }
}
/// One token of Live: a `#..` colour is a brush, a string a family, a number a float; anything else is not a token.
fn token_of(v: &Value) -> Option<TokenValue> {
    Some(match v {
        Value::Brush(Brush::SolidColor(c)) => TokenValue::Colour(*c),
        Value::String(t) => TokenValue::Text(t.to_string()),
        Value::Number(n) => TokenValue::Number(*n),
        _ => return None,
    })
}

/// Live's put of `g.p` as a part of the family, if the member is one of the family's.
pub(super) fn part_of(g: &str, p: &str, v: &Value) -> Option<Part> {
    Some(match g {
        "Nav" => Part::Nav(match p {
            "action" => NavPart::Action(s(v)?),
            "stack-depth" => NavPart::StackDepth(i(v)?),
            "can-back" => NavPart::CanBack(b(v)?),
            "params" => NavPart::Params(s(v)?),
            "page" => NavPart::Page(s(v)?),
            "route" => NavPart::Route(s(v)?),
            "leaving" => NavPart::Leaving(s(v)?),
            "leaving-params" => NavPart::LeavingParams(s(v)?),
            "leaving-page" => NavPart::LeavingPage(s(v)?),
            "previous-route" => NavPart::PreviousRoute(s(v)?),
            "focus-gen" => NavPart::FocusGen(i(v)?),
            "layer-params" => NavPart::LayerParams(s(v)?),
            "layer" => NavPart::Layer(s(v)?),
            _ => return None,
        }),
        "Lco" => Part::Lco(match p {
            "screen-w" => LcoPart::ScreenW(x(v)?),
            "screen-h" => LcoPart::ScreenH(x(v)?),
            "scale" => LcoPart::Scale(x(v)?),
            "design-height" => LcoPart::DesignHeight(i(v)?),
            "design-width" => LcoPart::DesignWidth(i(v)?),
            "api-minor" => LcoPart::ApiMinor(i(v)?),
            "app-version" => LcoPart::AppVersion(s(v)?),
            "features" => LcoPart::Features(list(v, text)?),
            "returning" => LcoPart::Returning(b(v)?),
            "starting" => LcoPart::Starting(b(v)?),
            "arriving" => LcoPart::Arriving(s(v)?),
            "entering" => LcoPart::Entering(b(v)?),
            _ => return None,
        }),
        "Motion" => Part::Motion(match p {
            "focus-ms" => MotionPart::FocusMs(i(v)?),
            "move-ms" => MotionPart::MoveMs(i(v)?),
            "panel-ms" => MotionPart::PanelMs(i(v)?),
            "page-ms" => MotionPart::PageMs(i(v)?),
            "leave-ms" => MotionPart::LeaveMs(i(v)?),
            "stagger-ms" => MotionPart::StaggerMs(i(v)?),
            "hero-ms" => MotionPart::HeroMs(i(v)?),
            "focus-curve" => MotionPart::FocusCurve(s(v)?),
            "panel-curve" => MotionPart::PanelCurve(s(v)?),
            "page-curve" => MotionPart::PageCurve(s(v)?),
            "scale" => MotionPart::Scale(x(v)?),
            "reduced" => MotionPart::Reduced(b(v)?),
            "idle" => MotionPart::Idle(b(v)?),
            _ => return None,
        }),
        "System" => Part::System(match p {
            "user-name" => SystemPart::UserName(s(v)?),
            "user-initial" => SystemPart::UserInitial(s(v)?),
            "time-text" => SystemPart::TimeText(s(v)?),
            "date-text" => SystemPart::DateText(s(v)?),
            "clock-24h" => SystemPart::Clock24h(b(v)?),
            "battery-pct" => SystemPart::BatteryPct(i(v)?),
            "charging" => SystemPart::Charging(b(v)?),
            "net-ok" => SystemPart::NetOk(b(v)?),
            "net-kind" => SystemPart::NetKind(s(v)?),
            "net-level" => SystemPart::NetLevel(i(v)?),
            _ => return None,
        }),
        "Session" => Part::Session(match p {
            "splash" => SessionPart::Splash(splash_of(st(v)?)),
            "primary" => SessionPart::Primary(running_of(st(v)?)),
            "running" => SessionPart::Running(list(v, running_of)?),
            "has-running" => SessionPart::HasRunning(b(v)?),
            _ => return None,
        }),
        "Dialog" => Part::Dialog(match p {
            "open" => DialogPart::Open(b(v)?),
            "spec" => DialogPart::Spec(dialog_spec_of(st(v)?)),
            _ => return None,
        }),
        "Toasts" => Part::Toasts(match p {
            "items" => ToastsPart::Items(list(v, toast_of)?),
            "history" => ToastsPart::History(list(v, toast_of)?),
            "unseen" => ToastsPart::Unseen(i(v)?),
            "quiet" => ToastsPart::Quiet(b(v)?),
            _ => return None,
        }),
        "Input" => Part::Input(match p {
            "last-device" => InputPart::LastDevice(s(v)?),
            "hints" => InputPart::Hints(list(v, hint_of)?),
            "pad-family" => InputPart::PadFamily(s(v)?),
            "glyph-set" => InputPart::GlyphSet(s(v)?),
            "pad-connected" => InputPart::PadConnected(b(v)?),
            "right-stick-x" => InputPart::RightStickX(x(v)?),
            "right-stick-y" => InputPart::RightStickY(x(v)?),
            "down" => InputPart::Down(s(v)?),
            "pad-battery" => InputPart::PadBattery(i(v)?),
            "pad-battery-bars" => InputPart::PadBatteryBars(i(v)?),
            "pad-battery-text" => InputPart::PadBatteryText(s(v)?),
            "pad-charging" => InputPart::PadCharging(b(v)?),
            "pad-model" => InputPart::PadModel(s(v)?),
            _ => return None,
        }),
        "Themes" => Part::Themes(match p {
            "active-id" => ThemesPart::ActiveId(s(v)?),
            "active-index" => ThemesPart::ActiveIndex(i(v)?),
            "active-messages" => ThemesPart::ActiveMessages(list(v, diagnostic_of)?),
            "installed" => ThemesPart::Installed(list(v, theme_of)?),
            "motion-scale" => ThemesPart::MotionScale(d(v)?),
            "motion-scale-text" => ThemesPart::MotionScaleText(s(v)?),
            "font-scale-text" => ThemesPart::FontScaleText(s(v)?),
            "slots" => ThemesPart::Slots(list(v, slot_of)?),
            "font-scale" => ThemesPart::FontScale(d(v)?),
            _ => return None,
        }),
        // every put of Live in `Tokens` is one token: its name is the member
        "Tokens" => Part::Tokens(TokenPart {
            name: p.to_string(),
            value: token_of(v)?,
        }),
        _ => return None,
    })
}
