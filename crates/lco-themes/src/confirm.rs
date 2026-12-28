//! The data of the console's confirmation questions (spec 4.4, 7.1): the kinds, and what the window
//! shows. Kept for the mock (`mock/forms.rs`) and for `lco-ui`'s `ConfirmKind` users; the Hub window
//! that drew them was deleted 2026-12-19 (the NXE confirm is `DialogSpec` in the Theme API).

/// One row of a confirmation: a key, its old and new value, and a tone.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ConfirmRowView {
    pub key: String,
    pub old: String,
    pub new: String,
    pub tone: String,
}

/// Every question the app's window asks (spec 7.1, the one list; D34). Two buttons, Cancel first.
/// It lives here, next to the window, so the theme kit's mock can open the real window for a kind
/// (spec 12.1 M1, `MockCase::ConfirmOpen`): the kind gives the action's colour and the default
/// labels of both buttons. The app's confirmation layer (`lco-ui`, `confirm.rs`) re-exports it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ConfirmKind {
    /// `Forms.save` with a command-like key dirty (D68), and a command-like row of the app's
    /// settings form (kind `path` or `command`)
    CommandSetting,
    /// `Library.delete-collection` and `collection.delete`
    CollectionDelete,
    /// a rename onto a name that exists merges two categories (D41)
    CollectionRenameMerge,
    /// `Manage.delete`: a tag, a status or a custom field
    ManageDelete,
    /// removing a field option that games use (6.12)
    FieldOptionRemove,
    /// `Presets.delete`
    PresetDelete,
    /// a playlist delete
    PlaylistDelete,
    /// "Replace the damaged rule?" (5.6, 6.10)
    ReplaceDamagedRule,
    /// Properties "Restore previous"
    PropertiesRestore,
    /// "Clear carried-over links" (D39)
    ClearCarriedLinks,
    /// "Your change was overwritten, saved again?": raised by the 2 s file tick, never by a theme
    OverwrittenResave,
    /// an extension's consent (asked again when its permissions change)
    ExtConsent,
    /// removing an extension
    ExtRemove,
    /// an extension action that asks (manifest `confirm`, kind `command`)
    ExtAction,
    /// a link an extension asks to open
    ExtOpenUrl,
    /// an extension's own `host.ui.prompt` of kind `confirm`
    ExtPrompt,
    /// an extension setting that names a program (its declared type)
    ExtCommandSetting,
    /// "Online details": a theme asked for them (`Online.request-consent`)
    OnlineDetails,
    /// the user's own IGDB keys are taken away (Settings, "Game details")
    KeysForget,
    /// a backup of a game's saves is put back
    SavesRestore,
    /// API 1.8: a past creation (an avatar the user made) is dropped for good (`Creations.forget`)
    AvatarForget,
    /// API 1.8: a figure takes the place of one the user made (`Avatar.choose`)
    AvatarReplace,
}

impl ConfirmKind {
    /// Every kind, in the order of spec 7.1.
    pub const ALL: [ConfirmKind; 22] = [
        ConfirmKind::CommandSetting,
        ConfirmKind::CollectionDelete,
        ConfirmKind::CollectionRenameMerge,
        ConfirmKind::ManageDelete,
        ConfirmKind::FieldOptionRemove,
        ConfirmKind::PresetDelete,
        ConfirmKind::PlaylistDelete,
        ConfirmKind::ReplaceDamagedRule,
        ConfirmKind::PropertiesRestore,
        ConfirmKind::ClearCarriedLinks,
        ConfirmKind::OverwrittenResave,
        ConfirmKind::ExtConsent,
        ConfirmKind::ExtRemove,
        ConfirmKind::ExtAction,
        ConfirmKind::ExtOpenUrl,
        ConfirmKind::ExtPrompt,
        ConfirmKind::ExtCommandSetting,
        ConfirmKind::OnlineDetails,
        ConfirmKind::KeysForget,
        ConfirmKind::SavesRestore,
        ConfirmKind::AvatarForget,
        ConfirmKind::AvatarReplace,
    ];

    /// The id written in the log and read by the e2e scripts.
    pub fn id(self) -> &'static str {
        match self {
            ConfirmKind::CommandSetting => "command",
            ConfirmKind::CollectionDelete => "collection-delete",
            ConfirmKind::CollectionRenameMerge => "collection-merge",
            ConfirmKind::ManageDelete => "manage-delete",
            ConfirmKind::FieldOptionRemove => "field-option-remove",
            ConfirmKind::PresetDelete => "preset-delete",
            ConfirmKind::PlaylistDelete => "playlist-delete",
            ConfirmKind::ReplaceDamagedRule => "replace-damaged-rule",
            ConfirmKind::PropertiesRestore => "properties-restore",
            ConfirmKind::ClearCarriedLinks => "clear-carried-links",
            ConfirmKind::OverwrittenResave => "overwritten-resave",
            ConfirmKind::ExtConsent => "ext-consent",
            ConfirmKind::ExtRemove => "ext-remove",
            ConfirmKind::ExtAction => "ext-action",
            ConfirmKind::ExtOpenUrl => "ext-open-url",
            ConfirmKind::ExtPrompt => "ext-prompt",
            ConfirmKind::ExtCommandSetting => "ext-command-setting",
            ConfirmKind::OnlineDetails => "online-details",
            ConfirmKind::KeysForget => "keys-forget",
            ConfirmKind::SavesRestore => "saves-restore",
            ConfirmKind::AvatarForget => "avatar-forget",
            ConfirmKind::AvatarReplace => "avatar-replace",
        }
    }

    /// Raised by the app itself, never by a theme call: exempt from rule (d) (spec 4.4, F8).
    pub fn system_raised(self) -> bool {
        self == ConfirmKind::OverwrittenResave
    }

    /// The action destroys something: the action button is drawn in the danger colour.
    pub fn danger(self) -> bool {
        matches!(
            self,
            ConfirmKind::CollectionDelete
                | ConfirmKind::CollectionRenameMerge
                | ConfirmKind::ManageDelete
                | ConfirmKind::FieldOptionRemove
                | ConfirmKind::PresetDelete
                | ConfirmKind::PlaylistDelete
                | ConfirmKind::ReplaceDamagedRule
                | ConfirmKind::ClearCarriedLinks
                | ConfirmKind::ExtRemove
                | ConfirmKind::KeysForget
                | ConfirmKind::SavesRestore
                | ConfirmKind::AvatarForget
                | ConfirmKind::AvatarReplace
        )
    }

    /// The action button's usual label (a question may name its own, for example "Remove").
    pub fn action_label(self) -> &'static str {
        match self {
            ConfirmKind::CommandSetting | ConfirmKind::ExtCommandSetting => "Save",
            ConfirmKind::CollectionDelete
            | ConfirmKind::ManageDelete
            | ConfirmKind::PresetDelete
            | ConfirmKind::PlaylistDelete => "Delete",
            ConfirmKind::CollectionRenameMerge => "Merge",
            ConfirmKind::FieldOptionRemove
            | ConfirmKind::KeysForget
            | ConfirmKind::AvatarForget => "Remove",
            ConfirmKind::ReplaceDamagedRule | ConfirmKind::AvatarReplace => "Replace",
            ConfirmKind::PropertiesRestore | ConfirmKind::SavesRestore => "Restore",
            ConfirmKind::ClearCarriedLinks => "Clear",
            ConfirmKind::OverwrittenResave => "Save again",
            ConfirmKind::ExtConsent | ConfirmKind::OnlineDetails => "Allow",
            ConfirmKind::ExtRemove => "Remove",
            ConfirmKind::ExtAction => "Run",
            ConfirmKind::ExtOpenUrl => "Open",
            ConfirmKind::ExtPrompt => "OK",
        }
    }

    /// The cancelling button's label: "Cancel", and "Not now" for the overwritten-change question
    /// (spec 4.4 F8, 6.2).
    pub fn cancel_label(self) -> &'static str {
        match self {
            ConfirmKind::OverwrittenResave => "Not now",
            _ => "Cancel",
        }
    }
}

/// What the app's confirmation window shows (spec 4.4): every text is made by the app, escaped and
/// cut before it gets here; Cancel is always the first button.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ConfirmView {
    pub title: String,
    /// "From <extension name>" above an extension's own words, else empty
    pub source: String,
    pub body: String,
    pub rows: Vec<ConfirmRowView>,
    /// the first row on screen and the focused row
    pub row_top: usize,
    pub row_focus: usize,
    /// the focused row in full, and how far it is scrolled (logical pixels)
    pub detail: String,
    pub detail_y: f32,
    /// the action button's label
    pub action: String,
    /// the cancelling button's label (empty draws "Cancel"; [`ConfirmKind::cancel_label`])
    pub cancel: String,
    /// 0 is Cancel, 1 the action
    pub focus: usize,
    /// false until every row has been on screen
    pub action_enabled: bool,
    pub danger: bool,
    pub hint: String,
}
