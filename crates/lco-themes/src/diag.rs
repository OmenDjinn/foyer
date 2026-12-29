//! Diagnostics: one message type for the CLI, the log, the Settings error panel and
//! `Themes.diagnostics` (spec 3.7). Format: `theme-id/path/file.slint:LINE:COL: message [code]`.

use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Info,
    Warning,
    Error,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Info => "info",
            Level::Warning => "warning",
            Level::Error => "error",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub level: Level,
    pub code: String,
    pub theme_id: String,
    /// path inside the theme folder (for a file of an ancestor: `<ancestor-id>/<path>`), may be empty
    pub file: String,
    pub line: u32,
    pub column: u32,
    pub message: String,
}

impl Diagnostic {
    pub fn new(level: Level, code: &str, theme_id: &str, message: impl Into<String>) -> Self {
        Diagnostic {
            level,
            code: code.to_string(),
            theme_id: theme_id.to_string(),
            file: String::new(),
            line: 0,
            column: 0,
            message: message.into(),
        }
    }
    pub fn error(code: &str, theme_id: &str, message: impl Into<String>) -> Self {
        Self::new(Level::Error, code, theme_id, message)
    }
    pub fn warning(code: &str, theme_id: &str, message: impl Into<String>) -> Self {
        Self::new(Level::Warning, code, theme_id, message)
    }
    pub fn info(code: &str, theme_id: &str, message: impl Into<String>) -> Self {
        Self::new(Level::Info, code, theme_id, message)
    }
    pub fn at(mut self, file: impl Into<String>, line: u32, column: u32) -> Self {
        self.file = file.into();
        self.line = line;
        self.column = column;
        self
    }
    pub fn is_error(&self) -> bool {
        self.level == Level::Error
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut loc = self.theme_id.clone();
        if !self.file.is_empty() {
            if !loc.is_empty() {
                loc.push('/');
            }
            loc.push_str(&self.file);
        }
        if self.line > 0 {
            loc.push_str(&format!(":{}:{}", self.line, self.column.max(1)));
        }
        if loc.is_empty() {
            write!(
                f,
                "{}: {} [{}]",
                self.level.as_str(),
                self.message,
                self.code
            )
        } else {
            write!(
                f,
                "{loc}: {}: {} [{}]",
                self.level.as_str(),
                self.message,
                self.code
            )
        }
    }
}

/// Stable codes (spec 3.7). New codes are additive.
pub mod code {
    pub const MANIFEST_MISSING: &str = "manifest-missing";
    pub const MANIFEST_PARSE: &str = "manifest-parse";
    pub const MANIFEST_INVALID: &str = "manifest-invalid";
    pub const ID_MISMATCH: &str = "id-mismatch";
    pub const ID_DUPLICATE: &str = "id-duplicate";
    pub const API_MAJOR: &str = "api-major-mismatch";
    pub const API_MINOR_NEWER: &str = "api-minor-newer";
    pub const MIN_APP: &str = "min-app";
    pub const REQUIRES_MISSING: &str = "requires-missing";
    pub const EXTENDS_MISSING: &str = "extends-missing";
    pub const EXTENDS_CYCLE: &str = "extends-cycle";
    pub const EXTENDS_DEPTH: &str = "extends-depth";
    pub const SCREEN_MISSING: &str = "screen-missing";
    pub const SCREEN_FAILED: &str = "screen-failed";
    pub const COMPILE_ERROR: &str = "compile-error";
    pub const EXPORT_MISSING: &str = "export-missing";
    pub const WRONG_TYPE: &str = "wrong-type";
    pub const FUNCTION_MISSING: &str = "function-missing";
    pub const COMPONENT_MISSING: &str = "component-missing";
    pub const IMPORT_ESCAPE: &str = "import-escape";
    pub const ASSET_ESCAPE: &str = "asset-escape";
    pub const ASSET_MISSING: &str = "asset-missing";
    pub const ASSET_TOO_LARGE: &str = "asset-too-large";
    /// an image format this build of Slint does not load (only PNG, JPEG and SVG do)
    pub const IMAGE_FORMAT: &str = "image-format";
    pub const DEAD_OVERRIDE: &str = "dead-override";
    pub const FONT_LICENSE: &str = "font-license";
    pub const PARAM_INVALID: &str = "param-invalid";
    pub const UNKNOWN_KEY: &str = "unknown-key";
    /// Added in hardening round 2 (additive): a `[[nav.roots]]` entry whose route the app cannot reach
    /// today; the host leaves it out of `Nav.roots`.
    pub const NAV_ROOT_UNREACHABLE: &str = "nav-root-unreachable";
    pub const SLOW_COMPILE: &str = "slow-compile";
    pub const INSTANTIATE_FAILED: &str = "instantiate-failed";
    pub const FOCUS_FAILED: &str = "focus-failed";
    pub const VALIDATOR_TIMEOUT: &str = "validator-timeout";
    /// Added by the engine (additive): the child process died or printed something unreadable.
    pub const VALIDATOR_CRASHED: &str = "validator-crashed";
    /// Added by the engine (additive): the validator program could not be started at all (missing
    /// or not executable). Says nothing about the theme.
    pub const VALIDATOR_UNAVAILABLE: &str = "validator-unavailable";
    /// Added by the engine (additive): the theme could not be found by id.
    pub const THEME_NOT_FOUND: &str = "theme-not-found";
    /// Added in the final checks (additive): a switch that finished while the safe screen was open
    /// is refused; the safe screen owns the window until Retry or a pick leaves it.
    pub const SAFE_SCREEN_OPEN: &str = "safe-screen-open";
    /// Added in phase 4 (additive; spec 4.4, D67): a `[confirm]` table the app does not use as
    /// written (the built-in palette instead, or a clamped size).
    pub const CONFIRM_STYLE: &str = "confirm-style";
    /// Added in phase 4 (additive; spec 7.1): no `.slint` source of the theme writes `Nav.zone`,
    /// or one writes a zone name the app has no hints for.
    pub const NAV_ZONE: &str = "nav-zone";
    /// Added in phase 6a (additive; spec 3.4): a file of `[sounds]` or `[audio.music]` is missing, or a
    /// music folder holds no song.
    pub const AUDIO_MISSING: &str = "audio-missing";
    /// Added in phase 6a: a sound or music file in a format the app does not play (only wav, ogg
    /// Vorbis, flac and mp3; Opus is refused).
    pub const AUDIO_FORMAT: &str = "audio-format";
    /// Added in phase 6a (a warning): a UI sound longer than 3 s.
    pub const SOUND_LONG: &str = "sound-long";
    /// Added in phase 6a: an `[audio.music]` key that is neither a route id nor `default`.
    pub const AUDIO_ROUTE: &str = "audio-route";
    /// Added in 1.9 (a warning): a theme that declares `api = "1.N"` uses a member of `@lco` that a newer
    /// minor added (`Lco.overlay` in a 1.8 theme). The message names the member, its version and the
    /// declared one: the theme would load and then read a property an older app does not have.
    pub const API_MEMBER_NEWER: &str = "api-member-newer";
    /// Added in 1.9 (a warning): `[overlay] file` names a file the theme's own folder lacks.
    pub const OVERLAY_FILE: &str = "overlay-file";
    /// Added after 1.42 (a warning): the theme has a guide of its own (`guide/guide-view.slint`) that the in-game
    /// overlay could not draw: its folder lacks one of `vocab::OVERLAY_GUIDE_FILES` or a file that these or the view
    /// import, or `theme.toml` has no `[overlay] file`.
    pub const OVERLAY_GUIDE: &str = "overlay-guide";
    /// Added in 1.54 (a warning): an `[[entrance.picture]] file` is not in the theme's own folder, or no picture.
    pub const ENTRANCE_PICTURE: &str = "entrance-picture";
    /// Added in 1.9 (a warning): a `[[tip]] picture` is neither a declared `[[slot]]` id nor a file.
    pub const TIP_PICTURE: &str = "tip-picture";
    /// Added in 1.9 (a warning): an id a theme's sources use (`Lco.asset("id")`, `Lco.asset-source("id")`, or
    /// `Lco.font("id")` for a `[[slot]]` of kind `font`), or a `[tokens]` value `slot:<id>`, that no `[[slot]]`
    /// declares and that is not an `[assets]` key, a file of `assets/` or a path either. Computed ids are not checked.
    pub const SLOT_UNDECLARED: &str = "slot-undeclared";
    /// Added in 1.9 (a warning): a `[[slot]]` whose `fallback` or `file` is not in the theme folder.
    pub const SLOT_FILE: &str = "slot-file";
    /// Added in 1.9 (a warning): a name in `[tokens]` that the `Tokens` global of `@lco` does not have.
    pub const TOKEN_UNKNOWN: &str = "token-unknown";
    /// Added in 1.9 (a warning): `Params.color-of("x")` (or `num-of`, `flag-of`, `text-of`) with an `x`
    /// that no `[[param]]` declares: the host returns the default of the type.
    pub const PARAM_OF_UNDECLARED: &str = "param-of-undeclared";
}
