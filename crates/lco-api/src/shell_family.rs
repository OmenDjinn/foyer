//! The shell family of the typed host (End 3, E3-5b.2b): the small globals Live puts all through a run, member by member.
//! Part 1 holds `Nav` and `Lco`, part 2 `Motion`, `System`, `Session`, `Dialog` and `Toasts`, part 3 `Input`, `Themes` and
//! `Tokens` (the last is an ordered name to value map: the keys are the theme's own).
//!
//! Same shape as [`crate::page_family`] (the shared `family!` macro): one state struct, one `*Part` enum per global, `apply`,
//! `push_*_part` (ONE send) and `push_*` (every member). The Hub keeps its own `push_nav` and `push_lco` (they work from
//! `NavState::view()` and compute `scale` themselves); Live sends its own values, so the Hub is unchanged.
//!
//! Pure logic, no Slint types.

use super::host::ApiHost;
use super::mirror::{
    Diagnostic, DialogSpec, DropSlot, Hint, RunningInfo, SplashInfo, ThemeInfo, ToastItem,
};
use slint::Color;

// ---- Nav

/// The members of `Nav` Live puts. `zone` (`in-out`) is written by the theme and only read by Live, `roots` and `root-index`
/// are not put by Live: none of the three is here.
#[derive(Clone, PartialEq, Debug)]
pub struct NavWords {
    /// `Nav.action`
    pub action: String,
    /// `Nav.stack-depth`
    pub stack_depth: i32,
    /// `Nav.can-back`
    pub can_back: bool,
    /// `Nav.params`
    pub params: String,
    /// `Nav.page`
    pub page: String,
    /// `Nav.route`
    pub route: String,
    /// `Nav.leaving`
    pub leaving: String,
    /// `Nav.leaving-params`
    pub leaving_params: String,
    /// `Nav.leaving-page`
    pub leaving_page: String,
    /// `Nav.previous-route`
    pub previous_route: String,
    /// `Nav.focus-gen` (Live counts it up: it reads the number back from the typed state)
    pub focus_gen: i32,
    /// `Nav.layer-params`
    pub layer_params: String,
    /// `Nav.layer`
    pub layer: String,
}

impl Default for NavWords {
    fn default() -> Self {
        NavWords {
            action: "none".into(),
            stack_depth: 1,
            can_back: false,
            params: String::new(),
            page: String::new(),
            route: "home".into(),
            leaving: String::new(),
            leaving_params: String::new(),
            leaving_page: String::new(),
            previous_route: String::new(),
            focus_gen: 0,
            layer_params: String::new(),
            layer: "none".into(),
        }
    }
}

family!(NavWords, NavPart, push_nav_part, push_nav_words, NAV_MEMBERS, "Nav";
    Action(String) set action "action",
    StackDepth(i32) set stack_depth "stack-depth",
    CanBack(bool) set can_back "can-back",
    Params(String) set params "params",
    Page(String) set page "page",
    Route(String) set route "route",
    Leaving(String) set leaving "leaving",
    LeavingParams(String) set leaving_params "leaving-params",
    LeavingPage(String) set leaving_page "leaving-page",
    PreviousRoute(String) set previous_route "previous-route",
    FocusGen(i32) set focus_gen "focus-gen",
    LayerParams(String) set layer_params "layer-params",
    Layer(String) set layer "layer",
);

// ---- Lco

/// The members of `Lco` Live puts.
#[derive(Clone, PartialEq, Debug)]
pub struct LcoWords {
    /// `Lco.screen-w`
    pub screen_w: f32,
    /// `Lco.screen-h`
    pub screen_h: f32,
    /// `Lco.scale` (Live's own, `screen-h / 1080`)
    pub scale: f32,
    /// `Lco.design-height`
    pub design_height: i32,
    /// `Lco.design-width`
    pub design_width: i32,
    /// `Lco.api-minor`
    pub api_minor: i32,
    /// `Lco.app-version`
    pub app_version: String,
    /// `Lco.features`
    pub features: Vec<String>,
    /// `Lco.returning`
    pub returning: bool,
    /// `Lco.starting`
    pub starting: bool,
    /// `Lco.arriving`
    pub arriving: String,
    /// `Lco.entering`
    pub entering: bool,
}

impl Default for LcoWords {
    fn default() -> Self {
        LcoWords {
            screen_w: 0.0,
            screen_h: 0.0,
            scale: 1.0,
            design_height: 1080,
            design_width: 0,
            api_minor: 0,
            app_version: String::new(),
            features: vec![],
            returning: false,
            starting: false,
            arriving: String::new(),
            entering: false,
        }
    }
}

family!(LcoWords, LcoPart, push_lco_part, push_lco_words, LCO_MEMBERS, "Lco";
    ScreenW(f32) set screen_w "screen-w",
    ScreenH(f32) set screen_h "screen-h",
    Scale(f32) set scale "scale",
    DesignHeight(i32) set design_height "design-height",
    DesignWidth(i32) set design_width "design-width",
    ApiMinor(i32) set api_minor "api-minor",
    AppVersion(String) set app_version "app-version",
    Features(Vec<String>) list features "features",
    Returning(bool) set returning "returning",
    Starting(bool) set starting "starting",
    Arriving(String) set arriving "arriving",
    Entering(bool) set entering "entering",
);

// ---- Motion (part 2)

/// The members of `Motion` Live puts (the three `out` durations and `dur` are the theme's own).
#[derive(Clone, PartialEq, Debug)]
pub struct MotionWords {
    /// `Motion.focus-ms`
    pub focus_ms: i32,
    /// `Motion.move-ms`
    pub move_ms: i32,
    /// `Motion.panel-ms`
    pub panel_ms: i32,
    /// `Motion.page-ms`
    pub page_ms: i32,
    /// `Motion.leave-ms`
    pub leave_ms: i32,
    /// `Motion.stagger-ms`
    pub stagger_ms: i32,
    /// `Motion.hero-ms`
    pub hero_ms: i32,
    /// `Motion.focus-curve`
    pub focus_curve: String,
    /// `Motion.panel-curve`
    pub panel_curve: String,
    /// `Motion.page-curve`
    pub page_curve: String,
    /// `Motion.scale`
    pub scale: f32,
    /// `Motion.reduced`
    pub reduced: bool,
    /// `Motion.idle` (put per pad event: per member, and Live reads it back from the typed copy)
    pub idle: bool,
}

impl Default for MotionWords {
    fn default() -> Self {
        MotionWords {
            focus_ms: 150,
            move_ms: 200,
            panel_ms: 200,
            page_ms: 300,
            leave_ms: 0,
            stagger_ms: 100,
            hero_ms: 500,
            focus_curve: "out-quad".into(),
            panel_curve: "out-quad".into(),
            page_curve: "swift".into(),
            scale: 1.0,
            reduced: false,
            idle: false,
        }
    }
}

family!(MotionWords, MotionPart, push_motion_part, push_motion_words, MOTION_MEMBERS, "Motion";
    FocusMs(i32) set focus_ms "focus-ms",
    MoveMs(i32) set move_ms "move-ms",
    PanelMs(i32) set panel_ms "panel-ms",
    PageMs(i32) set page_ms "page-ms",
    LeaveMs(i32) set leave_ms "leave-ms",
    StaggerMs(i32) set stagger_ms "stagger-ms",
    HeroMs(i32) set hero_ms "hero-ms",
    FocusCurve(String) set focus_curve "focus-curve",
    PanelCurve(String) set panel_curve "panel-curve",
    PageCurve(String) set page_curve "page-curve",
    Scale(f32) set scale "scale",
    Reduced(bool) set reduced "reduced",
    Idle(bool) set idle "idle",
);

// ---- System (part 2)

/// The members of `System` Live puts (volume is not Live's).
#[derive(Clone, PartialEq, Debug)]
pub struct SystemWords {
    /// `System.user-name`
    pub user_name: String,
    /// `System.user-initial`
    pub user_initial: String,
    /// `System.time-text`
    pub time_text: String,
    /// `System.date-text`
    pub date_text: String,
    /// `System.clock-24h` (put on every clock tick; `set` sends nothing when it did not change)
    pub clock_24h: bool,
    /// `System.battery-pct`, -1 without a battery
    pub battery_pct: i32,
    /// `System.charging`
    pub charging: bool,
    /// `System.net-ok`
    pub net_ok: bool,
    /// `System.net-kind` (1.57)
    pub net_kind: String,
    /// `System.net-level` (1.57)
    pub net_level: i32,
}

impl Default for SystemWords {
    fn default() -> Self {
        SystemWords {
            user_name: String::new(),
            user_initial: String::new(),
            time_text: String::new(),
            date_text: String::new(),
            clock_24h: true,
            battery_pct: -1,
            charging: false,
            net_ok: true,
            net_kind: String::new(),
            net_level: 0,
        }
    }
}

family!(SystemWords, SystemPart, push_system_part, push_system_words, SYSTEM_MEMBERS, "System";
    UserName(String) set user_name "user-name",
    UserInitial(String) set user_initial "user-initial",
    TimeText(String) set time_text "time-text",
    DateText(String) set date_text "date-text",
    Clock24h(bool) set clock_24h "clock-24h",
    BatteryPct(i32) set battery_pct "battery-pct",
    Charging(bool) set charging "charging",
    NetOk(bool) set net_ok "net-ok",
    NetKind(String) set net_kind "net-kind",
    NetLevel(i32) set net_level "net-level",
);

// ---- Session (part 2)

/// The members of `Session` Live puts.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct SessionWords {
    /// `Session.splash` (with `line`, which Live works out before the put)
    pub splash: SplashInfo,
    /// `Session.primary`
    pub primary: RunningInfo,
    /// `Session.running`
    pub running: Vec<RunningInfo>,
    /// `Session.has-running`
    pub has_running: bool,
}

family!(SessionWords, SessionPart, push_session_part, push_session_words, SESSION_MEMBERS, "Session";
    Splash(SplashInfo) set splash "splash",
    Primary(RunningInfo) set primary "primary",
    Running(Vec<RunningInfo>) list running "running",
    HasRunning(bool) set has_running "has-running",
);

// ---- Dialog (part 2)

/// The members of `Dialog` Live puts.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct DialogWords {
    /// `Dialog.open`
    pub open: bool,
    /// `Dialog.spec` (with `progress-text`, which Live works out before the put)
    pub spec: DialogSpec,
}

family!(DialogWords, DialogPart, push_dialog_part, push_dialog_words, DIALOG_MEMBERS, "Dialog";
    Open(bool) set open "open",
    Spec(DialogSpec) set spec "spec",
);

// ---- Toasts (part 2)

/// The members of `Toasts` Live puts.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct ToastsWords {
    /// `Toasts.items`
    pub items: Vec<ToastItem>,
    /// `Toasts.history` (1.49)
    pub history: Vec<ToastItem>,
    /// `Toasts.unseen` (1.49)
    pub unseen: i32,
    /// `Toasts.quiet` (1.49)
    pub quiet: bool,
}

family!(ToastsWords, ToastsPart, push_toasts_part, push_toasts_words, TOASTS_MEMBERS, "Toasts";
    Items(Vec<ToastItem>) list items "items",
    History(Vec<ToastItem>) fresh history "history",
    Unseen(i32) set unseen "unseen",
    Quiet(bool) set quiet "quiet",
);

// ---- Input (part 3)

/// The members of `Input` Live puts (`rumble` is a callback). The sticks and `down` are put per pad event: each is one
/// `set` of one member, never the whole state. `pad-battery` is Live's too since part 3 (the net's `pad` step puts it).
#[derive(Clone, PartialEq, Debug)]
pub struct InputWords {
    /// `Input.last-device`
    pub last_device: String,
    /// `Input.hints`
    pub hints: Vec<Hint>,
    /// `Input.pad-family`
    pub pad_family: String,
    /// `Input.glyph-set`
    pub glyph_set: String,
    /// `Input.pad-connected`
    pub pad_connected: bool,
    /// `Input.right-stick-x`
    pub right_stick_x: f32,
    /// `Input.right-stick-y`
    pub right_stick_y: f32,
    /// `Input.down`
    pub down: String,
    /// `Input.pad-battery`
    pub pad_battery: i32,
    /// `Input.pad-battery-bars` (1.43)
    pub pad_battery_bars: i32,
    /// `Input.pad-battery-text` (1.43)
    pub pad_battery_text: String,
    /// `Input.pad-charging` (1.43)
    pub pad_charging: bool,
    /// `Input.pad-model` (1.44)
    pub pad_model: String,
}

impl Default for InputWords {
    fn default() -> Self {
        InputWords {
            last_device: "keyboard".into(),
            hints: vec![],
            pad_family: "xbox".into(),
            glyph_set: "xbox".into(),
            pad_connected: false,
            right_stick_x: 0.0,
            right_stick_y: 0.0,
            down: String::new(),
            pad_battery: -1,
            pad_battery_bars: -1,
            pad_battery_text: String::new(),
            pad_charging: false,
            pad_model: String::new(),
        }
    }
}

family!(InputWords, InputPart, push_input_part, push_input_words, INPUT_MEMBERS, "Input";
    LastDevice(String) set last_device "last-device",
    Hints(Vec<Hint>) fresh hints "hints",
    PadFamily(String) set pad_family "pad-family",
    GlyphSet(String) set glyph_set "glyph-set",
    PadConnected(bool) set pad_connected "pad-connected",
    RightStickX(f32) set right_stick_x "right-stick-x",
    RightStickY(f32) set right_stick_y "right-stick-y",
    Down(String) set down "down",
    PadBattery(i32) set pad_battery "pad-battery",
    PadBatteryBars(i32) set pad_battery_bars "pad-battery-bars",
    PadBatteryText(String) set pad_battery_text "pad-battery-text",
    PadCharging(bool) set pad_charging "pad-charging",
    PadModel(String) set pad_model "pad-model",
);

// ---- Themes (part 3)

/// The members of `Themes` Live puts (the variants, palettes, diagnostics, `busy` and the rest are the Hub's).
#[derive(Clone, PartialEq, Debug)]
pub struct ThemesWords {
    /// `Themes.active-id`
    pub active_id: String,
    /// `Themes.active-index`
    pub active_index: i32,
    /// `Themes.active-messages`
    pub active_messages: Vec<Diagnostic>,
    /// `Themes.installed`
    pub installed: Vec<ThemeInfo>,
    /// `Themes.motion-scale` (an `f64`: Live reads it back and saves the step it works out from it)
    pub motion_scale: f64,
    /// `Themes.motion-scale-text`
    pub motion_scale_text: String,
    /// `Themes.font-scale-text`
    pub font_scale_text: String,
    /// `Themes.slots`
    pub slots: Vec<DropSlot>,
    /// `Themes.font-scale` (put since 1.49; an `f64` for the reason of `motion_scale`)
    pub font_scale: f64,
}

impl Default for ThemesWords {
    fn default() -> Self {
        ThemesWords {
            active_id: String::new(),
            active_index: 0,
            active_messages: vec![],
            installed: vec![],
            motion_scale: 1.0,
            motion_scale_text: "100 %".into(),
            font_scale_text: "100 %".into(),
            slots: vec![],
            font_scale: 1.0,
        }
    }
}

family!(ThemesWords, ThemesPart, push_themes_part, push_themes_words, THEMES_MEMBERS, "Themes";
    ActiveId(String) set active_id "active-id",
    ActiveIndex(i32) set active_index "active-index",
    ActiveMessages(Vec<Diagnostic>) list active_messages "active-messages",
    Installed(Vec<ThemeInfo>) list installed "installed",
    MotionScale(f64) set motion_scale "motion-scale",
    MotionScaleText(String) set motion_scale_text "motion-scale-text",
    FontScaleText(String) set font_scale_text "font-scale-text",
    Slots(Vec<DropSlot>) list slots "slots",
    FontScale(f64) set font_scale "font-scale",
);

// ---- Tokens (part 3)

/// One value of `Tokens`, in the shape Live puts it: a colour (a `#..` string of the theme's toml), a family name (any other
/// string) or a number (`weight`, `weight-strong`, `weight-title` and `lift` as they are, the rest already times the px).
#[derive(Clone, PartialEq, Debug)]
pub enum TokenValue {
    /// a colour, sent as a brush
    Colour(Color),
    /// a font family
    Text(String),
    /// a float (an int member takes it as Live sends it)
    Number(f64),
}

/// The tokens of the active theme as Live puts them: its own toml keys in the order of the put. The keys are the theme's, not
/// a fixed list, so this is an ordered name to value map and not a family of members. A key the theme's contract does not
/// have is sent like any other and the instance refuses it: the host keeps the refusal (`take_errors`) and Live's own
/// `put` kept the same in a warning, so the outcome is the same and quiet.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct TokensState {
    /// name (the toml key as it is) to value, in the order first put
    pub items: Vec<(String, TokenValue)>,
}

/// ONE token: one send.
#[derive(Clone, PartialEq, Debug)]
pub struct TokenPart {
    /// the member's name
    pub name: String,
    /// its value
    pub value: TokenValue,
}

impl TokenPart {
    /// The part into the state: a name already there keeps its place and takes the value, a new one goes last.
    pub fn apply(&self, s: &mut TokensState) {
        match s.items.iter_mut().find(|(n, _)| *n == self.name) {
            Some(slot) => slot.1 = self.value.clone(),
            None => s.items.push((self.name.clone(), self.value.clone())),
        }
    }
    /// The member's name in `api.slint`.
    pub fn member(&self) -> &str {
        &self.name
    }
}

/// ONE member of `Tokens`: one send.
pub fn push_token_part(h: &mut ApiHost, p: &TokenPart) {
    match &p.value {
        TokenValue::Colour(c) => h.set("Tokens", &p.name, c),
        TokenValue::Text(t) => h.set("Tokens", &p.name, t),
        TokenValue::Number(x) => h.set("Tokens", &p.name, x),
    }
}

/// Every token of the state.
pub fn push_tokens(h: &mut ApiHost, s: &TokensState) {
    for (name, value) in &s.items {
        push_token_part(
            h,
            &TokenPart {
                name: name.clone(),
                value: value.clone(),
            },
        );
    }
}

/// How the host takes `global.member` of the shell family (`set`, `list`, `fresh`, ...), `None` for one it does not send
/// (E3-5b.2b: a test checks that every list the theme copies or watches is `fresh`).
#[cfg(test)]
pub(crate) fn member_kind(global: &str, member: &str) -> Option<&'static str> {
    match global {
        "Nav" => NavPart::kind_of(member),
        "Lco" => LcoPart::kind_of(member),
        "Motion" => MotionPart::kind_of(member),
        "System" => SystemPart::kind_of(member),
        "Session" => SessionPart::kind_of(member),
        "Dialog" => DialogPart::kind_of(member),
        "Toasts" => ToastsPart::kind_of(member),
        "Input" => InputPart::kind_of(member),
        "Themes" => ThemesPart::kind_of(member),
        _ => None,
    }
}
