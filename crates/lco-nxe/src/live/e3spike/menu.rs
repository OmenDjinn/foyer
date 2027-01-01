// SPDX-License-Identifier: GPL-3.0-only
//! The menu family of the typed layer (E3-5b.2c part 1): `Actions`, `GuideMenu`, `TextEntry`, `Achievements` and
//! `Extensions` (the leftovers of `Picker` and `GamePage` are in `page.rs`).
//!
//! Like `shell.rs`: one put of Live is one `Part`, applied to the held state and sent alone; a value that is not the member's
//! shape is not taken (`part_of` answers `None`), so the put goes the string way and is counted. Every list is sent `fresh`
//! (`lco_api::menu_family`).

use super::shell::{b, i, list, s, x};
use super::*;
use lco_api::menu_family::*;
use lco_api::mirror::{GuideCard, OskKey, OskRow};

/// What the typed layer holds of the family.
#[derive(Default)]
pub(super) struct MenuHeld {
    pub(super) actions: ActionsWords,
    pub(super) guide_menu: GuideMenuWords,
    pub(super) text_entry: TextEntryWords,
    pub(super) achievements: AchievementsWords,
    pub(super) extensions: ExtensionsWords,
    pub(super) avatar: AvatarWords,
    pub(super) channels: ChannelsWords,
}

/// One member of the family.
#[derive(Clone)]
pub(super) enum Part {
    Actions(ActionsPart),
    GuideMenu(GuideMenuPart),
    TextEntry(TextEntryPart),
    Achievements(AchievementsPart),
    Extensions(ExtensionsPart),
    Avatar(AvatarPart),
    Channels(ChannelsPart),
}

impl Part {
    /// The part into the held state.
    pub(super) fn apply(&self, h: &mut MenuHeld) {
        match self {
            Part::Actions(p) => p.apply(&mut h.actions),
            Part::GuideMenu(p) => p.apply(&mut h.guide_menu),
            Part::TextEntry(p) => p.apply(&mut h.text_entry),
            Part::Achievements(p) => p.apply(&mut h.achievements),
            Part::Extensions(p) => p.apply(&mut h.extensions),
            Part::Avatar(p) => p.apply(&mut h.avatar),
            Part::Channels(p) => p.apply(&mut h.channels),
        }
    }
}

/// The part into the host: one send.
pub(super) fn send(h: &mut ApiHost, p: &Part) {
    match p {
        Part::Actions(p) => push_actions_part(h, p),
        Part::GuideMenu(p) => push_guide_menu_part(h, p),
        Part::TextEntry(p) => push_text_entry_part(h, p),
        Part::Achievements(p) => push_achievements_part(h, p),
        Part::Extensions(p) => push_extensions_part(h, p),
        Part::Avatar(p) => push_avatar_part(h, p),
        Part::Channels(p) => push_channels_part(h, p),
    }
}

/// The globals of the family.
pub(super) fn is_menu(g: &str) -> bool {
    matches!(
        g,
        "Actions"
            | "GuideMenu"
            | "TextEntry"
            | "Achievements"
            | "Extensions"
            | "Avatar"
            | "Channels"
    )
}

/// What Live reads back of the family after a put (`Live::get`): the typed copy as a value (a send held in `pending` is not
/// on the instance yet). `None`: not a member read this way: ask the instance.
pub(super) fn readback(h: &MenuHeld, g: &str, p: &str) -> Option<Value> {
    use lco_api::value::ToValue;
    Some(match (g, p) {
        // the guide's rows follow these two (`guide_menu`), the menu's target is read by its answers
        ("Actions", "main") => h.actions.main.to_value(),
        ("Actions", "power") => h.actions.power.to_value(),
        ("Actions", "menu-target-kind") => h.actions.menu_target_kind.to_value(),
        ("Actions", "menu-target-id") => h.actions.menu_target_id.to_value(),
        ("Actions", "game") => h.actions.game.to_value(),
        ("Actions", "menu") => h.actions.menu.to_value(),
        ("Actions", "menu-depth") => h.actions.menu_depth.to_value(),
        ("TextEntry", "value") => h.text_entry.value.to_value(),
        ("TextEntry", "cursor") => h.text_entry.cursor.to_value(),
        ("TextEntry", "active") => h.text_entry.active.to_value(),
        ("TextEntry", "owner") => h.text_entry.owner.to_value(),
        // the avatar host's readbacks (`avatar_cards`, `has_avatar`, `avatar_lives`) and the figures channel
        ("Extensions", "installed") => h.extensions.installed.to_value(),
        ("Extensions", "shown") => h.extensions.shown.to_value(),
        ("Extensions", "tab") => h.extensions.tab.to_value(),
        ("Avatar", "own") => h.avatar.own.to_value(),
        ("Avatar", "presets") => h.avatar.presets.to_value(),
        ("Avatar", "source") => h.avatar.source.to_value(),
        ("Avatar", "live") => h.avatar.live.to_value(),
        _ => return None,
    })
}

pub(super) fn action_of(r: &Value) -> ActionItem {
    ActionItem {
        id: tx(r, "id"),
        label: tx(r, "label"),
        icon: tx(r, "icon"),
        group: tx(r, "group"),
        enabled: fl(r, "enabled"),
        danger: fl(r, "danger"),
        checked: fl(r, "checked"),
        has_submenu: fl(r, "has-submenu"),
        hint: tx(r, "hint"),
        glyph: tx(r, "glyph"),
        quit: fl(r, "quit"),
        // 1.35: the meter of a hot row
        level: num(&field(r, "level")) as f32,
        sign: tx(r, "sign"),
    }
}
fn card_of(r: &Value) -> GuideCard {
    GuideCard {
        id: tx(r, "id"),
        kind: tx(r, "kind"),
        head: tx(r, "head"),
        title: tx(r, "title"),
        line: tx(r, "line"),
        text: tx(r, "text"),
        icon: tx(r, "icon"),
        picture: img(field(r, "picture")),
        has_picture: fl(r, "has-picture"),
        progress: num(&field(r, "progress")) as f32,
        action: tx(r, "action"),
        key: tx(r, "key"),
        rows: list(&field(r, "rows"), action_of).unwrap_or_default(),
        wide: img(field(r, "wide")),
        has_wide: fl(r, "has-wide"),
        capture: tx(r, "capture"),
    }
}
pub(super) fn osk_key_of(r: &Value) -> OskKey {
    OskKey {
        label: tx(r, "label"),
        action: tx(r, "action"),
        wide: int_of(r, "wide"),
        kind: tx(r, "kind"),
        enabled: fl(r, "enabled"),
        active: fl(r, "active"),
    }
}
fn preset_of(r: &Value) -> lco_api::mirror::AvatarPreset {
    lco_api::mirror::AvatarPreset {
        id: tx(r, "id"),
        label: tx(r, "label"),
        tone: tx(r, "tone"),
    }
}
fn permission_of(r: &Value) -> lco_api::mirror::PermissionItem {
    lco_api::mirror::PermissionItem {
        id: tx(r, "id"),
        label: tx(r, "label"),
        detail: tx(r, "detail"),
        level: tx(r, "level"),
        granted: fl(r, "granted"),
    }
}
/// One extension of the page (the host's `ExtensionInfo` struct as a value).
fn extension_of(r: &Value) -> lco_api::mirror::ExtensionInfo {
    lco_api::mirror::ExtensionInfo {
        id: tx(r, "id"),
        name: tx(r, "name"),
        version: tx(r, "version"),
        author: tx(r, "author"),
        summary: tx(r, "summary"),
        kinds: list(&field(r, "kinds"), text).unwrap_or_default(),
        state: tx(r, "state"),
        enabled: fl(r, "enabled"),
        bundled: fl(r, "bundled"),
        error: tx(r, "error"),
        permissions: list(&field(r, "permissions"), permission_of).unwrap_or_default(),
        has_settings: fl(r, "has-settings"),
        attention: tx(r, "attention"),
        state_text: tx(r, "state-text"),
        second_line: tx(r, "second-line"),
        details: tx(r, "details"),
        removable: fl(r, "removable"),
        title_text: tx(r, "title-text"),
        official: fl(r, "official"),
        action: tx(r, "action"),
        action_text: tx(r, "action-text"),
    }
}
thread_local! {
    /// Set by a converter below when a nested value is not the shape it must be: `part_of` then answers `None` (part 2, review note a).
    static WRONG_SHAPE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
fn wrong_shape() {
    WRONG_SHAPE.with(|f| f.set(true));
}
pub(super) fn osk_row_of(r: &Value) -> OskRow {
    let keys = field(r, "keys");
    // a row without `keys` (`Void`) is an empty row; a String where a list belongs is a wrong shape
    if !matches!(keys, Value::Model(_) | Value::Void) {
        wrong_shape();
    }
    OskRow {
        keys: super::super::forms::items_of(&keys)
            .iter()
            .map(osk_key_of)
            .collect(),
    }
}
/// The rows of a list of strings; an element that is not a string is a wrong shape.
fn words(v: &Value) -> Option<Vec<String>> {
    list(v, |e| {
        if !matches!(e, Value::String(_)) {
            wrong_shape();
        }
        text(e)
    })
}

/// Live's put of `g.p` as a part of the family, if the member is one of the family's.
pub(super) fn part_of(g: &str, p: &str, v: &Value) -> Option<Part> {
    WRONG_SHAPE.with(|f| f.set(false));
    let part = build(g, p, v);
    if WRONG_SHAPE.with(|f| f.replace(false)) {
        return None;
    }
    part
}

fn build(g: &str, p: &str, v: &Value) -> Option<Part> {
    Some(match g {
        "Actions" => Part::Actions(match p {
            "game" => ActionsPart::Game(list(v, action_of)?),
            "menu" => ActionsPart::Menu(list(v, action_of)?),
            "menu-title" => ActionsPart::MenuTitle(s(v)?),
            "menu-subtitle" => ActionsPart::MenuSubtitle(s(v)?),
            "menu-depth" => ActionsPart::MenuDepth(i(v)?),
            "menu-target-kind" => ActionsPart::MenuTargetKind(s(v)?),
            "menu-target-id" => ActionsPart::MenuTargetId(s(v)?),
            "main" => ActionsPart::Main(list(v, action_of)?),
            "power" => ActionsPart::Power(list(v, action_of)?),
            "pause" => ActionsPart::Pause(list(v, action_of)?),
            _ => return None,
        }),
        "GuideMenu" => Part::GuideMenu(match p {
            "player" => GuideMenuPart::Player(list(v, action_of)?),
            "controllers" => GuideMenuPart::Controllers(list(v, action_of)?),
            "system" => GuideMenuPart::System(list(v, action_of)?),
            "tabs" => GuideMenuPart::Tabs(words(v)?),
            "empty" => GuideMenuPart::Empty(words(v)?),
            "quick-head" => GuideMenuPart::QuickHead(s(v)?),
            "shelves" => GuideMenuPart::Shelves(list(v, action_of)?),
            "shelf-empty" => GuideMenuPart::ShelfEmpty(words(v)?),
            "share" => GuideMenuPart::Share(list(v, action_of)?),
            "share-name" => GuideMenuPart::ShareName(s(v)?),
            "all-tabs" => GuideMenuPart::AllTabs(words(v)?),
            "tab-list" => GuideMenuPart::TabList(words(v)?),
            "tab-kinds" => GuideMenuPart::TabKinds(words(v)?),
            "tab-empty" => GuideMenuPart::TabEmpty(words(v)?),
            "tab-start" => GuideMenuPart::TabStart(i(v)?),
            "share-open" => GuideMenuPart::ShareOpen(b(v)?),
            "share-options" => GuideMenuPart::ShareOptions(list(v, action_of)?),
            "menu-id" => GuideMenuPart::MenuId(s(v)?),
            "menu-items" => GuideMenuPart::MenuItems(list(v, action_of)?),
            "cards" => GuideMenuPart::Cards(list(v, card_of)?),
            "foot" => GuideMenuPart::Foot(card_of(v)),
            _ => return None,
        }),
        "TextEntry" => Part::TextEntry(match p {
            "active" => TextEntryPart::Active(b(v)?),
            "owner" => TextEntryPart::Owner(s(v)?),
            "title" => TextEntryPart::Title(s(v)?),
            "value" => TextEntryPart::Value(s(v)?),
            "layout" => TextEntryPart::Layout(s(v)?),
            "cursor" => TextEntryPart::Cursor(i(v)?),
            "before-cursor" => TextEntryPart::BeforeCursor(s(v)?),
            "max-length" => TextEntryPart::MaxLength(i(v)?),
            "shift" => TextEntryPart::Shift(b(v)?),
            "page" => TextEntryPart::Page(s(v)?),
            "keys" => TextEntryPart::Keys(list(v, osk_row_of)?),
            "error" => TextEntryPart::Error(s(v)?),
            "suggestions" => TextEntryPart::Suggestions(list(v, choice_of)?),
            "hint" => TextEntryPart::Hint(s(v)?),
            "pad-grid" => TextEntryPart::PadGrid(list(v, osk_row_of)?),
            "side-keys" => TextEntryPart::SideKeys(list(v, osk_key_of)?),
            "type-grid" => TextEntryPart::TypeGrid(list(v, osk_row_of)?),
            "done-label" => TextEntryPart::DoneLabel(s(v)?),
            _ => return None,
        }),
        "Achievements" => Part::Achievements(match p {
            "empty-text" => AchievementsPart::EmptyText(s(v)?),
            "summary" => AchievementsPart::Summary(s(v)?),
            _ => return None,
        }),
        "Extensions" => Part::Extensions(match p {
            "empty-text" => ExtensionsPart::EmptyText(s(v)?),
            "installed" => ExtensionsPart::Installed(list(v, extension_of)?),
            "last-error" => ExtensionsPart::LastError(s(v)?),
            "host-state" => ExtensionsPart::HostState(s(v)?),
            "host-note" => ExtensionsPart::HostNote(s(v)?),
            "tabs" => ExtensionsPart::Tabs(words(v)?),
            "tab" => ExtensionsPart::Tab(i(v)?),
            "shown" => ExtensionsPart::Shown(list(v, extension_of)?),
            _ => return None,
        }),
        // `cards`, `edit-cards` and `edit-start` are the avatar pages' (taken in `Spike::take`'s own match)
        "Avatar" => Part::Avatar(match p {
            "available" => AvatarPart::Available(b(v)?),
            "live" => AvatarPart::Live(b(v)?),
            "tick" => AvatarPart::Tick(i(v)?),
            "revision" => AvatarPart::Revision(i(v)?),
            "aspect" => AvatarPart::Aspect(x(v)?),
            "feet" => AvatarPart::Feet(x(v)?),
            "fill" => AvatarPart::Fill(x(v)?),
            "source" => AvatarPart::Source(s(v)?),
            "name" => AvatarPart::Name(s(v)?),
            "credit" => AvatarPart::Credit(s(v)?),
            "presets" => AvatarPart::Presets(list(v, preset_of)?),
            "own" => AvatarPart::Own(list(v, preset_of)?),
            _ => return None,
        }),
        // the six group members (`sub`, `sub-current`, ...) are `Spike::take`'s own match
        "Channels" => Part::Channels(match p {
            "list" => ChannelsPart::List(list(v, channel_of)?),
            "current" => ChannelsPart::Current(i(v)?),
            "start" => ChannelsPart::Start(i(v)?),
            _ => return None,
        }),
        _ => return None,
    })
}
