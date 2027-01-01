//! The small decisions a theme used to make about words and answers (Theme API 1.21), made once for every host:
//! the console, the in-game overlay and the Hub fill the same members of the API with these.
//!
//! Each function holds what a `.slint` file used to work out for itself; the tests in `ui_words_tests.rs`
//! pin the old outputs.

/// `Lco.tr` of every host that has no translations: the text as it is.
pub fn tr(s: &str) -> String {
    s.to_string()
}

/// The fallback title of "Nothing here yet" (`Picker.empty-text`).
pub const EMPTY_TEXT: &str = "Nothing here yet";

/// `DialogSpec.confirm`: the short two-button question about one thing (the stop question and the power question).
pub fn dialog_confirm(id: &str, buttons: usize) -> bool {
    (id == "stop" || id == "power") && buttons == 2
}

/// `Dialog.cancel`: the index of the button that answers B. `cancel_index` when it names a button, else the one
/// button of a dialog that is not a "progress" one, else nothing.
pub fn dialog_cancel(cancel_index: i64, buttons: usize, kind: &str) -> Option<usize> {
    if cancel_index >= 0 && (cancel_index as usize) < buttons {
        Some(cancel_index as usize)
    } else if buttons == 1 && kind != "progress" {
        Some(0)
    } else {
        None
    }
}

/// `ToastItem.shown`: the text, and for a job with progress two spaces and the percent. The percent is
/// computed on an `f32`, rounded away from zero, as Slint's `Math.round(progress * 100)` does.
pub fn toast_shown(text: &str, progress: f32) -> String {
    if progress >= 0.0 {
        format!("{text}  {}%", (progress * 100.0).round() as i64)
    } else {
        text.to_string()
    }
}

/// `ToastItem.pinned`: the toast that stands in the place of a notice.
pub fn toast_pinned(id: &str) -> bool {
    id == "notice"
}

/// What `Toasts.press` does with a toast.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    /// run the toast's own action (`Toasts.activate`)
    Activate,
    /// take the toast away (`Toasts.dismiss`)
    Dismiss,
}

/// `Toasts.press`: the action when the toast has a label for one, else it goes.
pub fn toast_press(action_label: &str) -> Press {
    if action_label.is_empty() {
        Press::Dismiss
    } else {
        Press::Activate
    }
}

/// `Hint.face`: the letter on an empty disc for a face button on this pad family; "" where the glyph is drawn
/// by the art (Xbox, "universal", every other glyph).
pub fn hint_face(family: &str, glyph: &str) -> &'static str {
    if !matches!(glyph, "a" | "b" | "x" | "y") {
        return "";
    }
    let g = |a: &'static str, b: &'static str, x: &'static str, y: &'static str| match glyph {
        "a" => a,
        "b" => b,
        "x" => x,
        _ => y,
    };
    match family {
        "playstation" => g("\u{2715}", "\u{25cb}", "\u{25a1}", "\u{25b3}"),
        "playstation-swapped" => g("\u{25cb}", "\u{2715}", "\u{25b3}", "\u{25a1}"),
        "nintendo" => g("B", "A", "Y", "X"),
        _ => "",
    }
}

/// `DialogSpec.subject-name` as the quit question draws it: the name, or the fixed word for what has none
/// ("The game", "The app" for `subject-kind` "app").
pub fn subject_shown(kind: &str, name: &str) -> String {
    if !name.is_empty() {
        name.to_string()
    } else if kind == "app" {
        tr("The app")
    } else {
        tr("The game")
    }
}

/// `Choice.shown`: the count when it is known, else the detail, else (for a list of games, on a real row) an em dash.
pub fn choice_shown(has_count: bool, count: i64, detail: &str, dash: bool) -> String {
    if has_count {
        count.to_string()
    } else if !detail.is_empty() {
        detail.to_string()
    } else if dash {
        "\u{2014}".to_string()
    } else {
        String::new()
    }
}

/// How a row of the open menu is run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuCall {
    /// `Actions.invoke(id, game key)`
    Invoke {
        /// the action
        id: String,
        /// the game
        key: String,
    },
    /// `Actions.invoke-on(id, kind, target)`
    InvokeOn {
        /// the action
        id: String,
        /// what the menu is about
        kind: String,
        /// which one
        target: String,
    },
}

/// `Actions.invoke-menu`: a menu about a game (or about nothing) runs the row on that game, the game in front when
/// the menu names none; any other menu runs it on its target.
pub fn menu_call(id: &str, kind: &str, target: &str, selected: &str) -> MenuCall {
    if kind == "game" || kind == "none" || kind.is_empty() {
        let key = if kind == "game" && !target.is_empty() {
            target
        } else {
            selected
        };
        MenuCall::Invoke {
            id: id.into(),
            key: key.into(),
        }
    } else {
        MenuCall::InvokeOn {
            id: id.into(),
            kind: kind.into(),
            target: target.into(),
        }
    }
}

/// The last row of a menu while an Undo is pending (the pad's way to the toast's Undo, 6.6): the Hub's words.
pub fn undo_row_label(what: &str) -> String {
    format!("Undo: {what}")
}

/// The word on the toast that offers an Undo (and on the context menu's row for it).
pub const UNDO_WORD: &str = "Undo";
/// The notice of an Undo pressed while the writer is busy: the Undo stays on offer.
pub const UNDO_AGAIN_TOAST: &str = "Still saving. Press Undo again in a moment.";

/// The Rules editor's question when it is left with changes that are not saved: title, body, the yes word.
pub const RULES_LEAVE_TITLE: &str = "Leave without saving?";
/// The body of that question.
pub const RULES_LEAVE_BODY: &str = "The rule has changes that are not saved.";
/// The yes word of that question.
pub const RULES_LEAVE_ALLOW: &str = "Discard";
/// The question that comes before a damaged stored rule is replaced: title, body, the yes word.
pub const RULES_REPLACE_TITLE: &str = "Replace the damaged rule?";
/// The body of that question.
pub const RULES_REPLACE_BODY: &str =
    "The stored rule could not be read. Saving replaces it with this one.";
/// The yes word of that question.
pub const RULES_REPLACE_ALLOW: &str = "Replace";
/// The notice of Save on a rule the engine cannot store yet and names no error for.
pub const RULES_CANNOT_SAVE: &str = "The rule cannot be saved yet";
/// The notice of Save while the engine has not yet judged the rule as it is now.
pub const RULES_CHECKING: &str = "The rule is still being checked. Press Save again in a moment.";

/// `Actions.menu-subtitle`: the subtitle of the game in front under the title of a menu about that game.
pub fn menu_subtitle(kind: &str, target: &str, selected: &str, subtitle: &str) -> String {
    if kind == "game" && selected == target {
        subtitle.to_string()
    } else {
        String::new()
    }
}

/// "1 game" or "N games" (also "0 games"): the count line of a list, a group or a search.
pub fn games_count(n: i64) -> String {
    if n == 1 {
        tr("1 game")
    } else {
        format!("{n} {}", tr("games"))
    }
}

/// `Library.view-count-text`: the title of the view, two spaces after a colon, and its game count ("Favourites:  3 games");
/// just the count when the view has no title.
pub fn view_count_text(title: &str, total: i64) -> String {
    let colon = if title.is_empty() { "" } else { ":  " };
    format!("{title}{colon}{}", games_count(total))
}

/// `Library.filter-summary`: what follows the subtitle of a view that is filtered, "   |   " and the label of the first
/// filter chip, and " +N" for the others; "" when no filter is on.
pub fn filter_summary(labels: &[String]) -> String {
    match labels.first() {
        None => String::new(),
        Some(first) => {
            let more = if labels.len() > 1 {
                format!(" +{}", labels.len() - 1)
            } else {
                String::new()
            };
            format!("   |   {first}{more}")
        }
    }
}

/// `Library.empty-text`: what the list says when it has no game, by `Library.empty-reason`, then a blank line and
/// `Library.empty-note` when there is one.
pub fn library_empty_text(reason: &str, note: &str) -> String {
    let head = match reason {
        "no-games" => tr("Lutris has no games yet."),
        "filtered-out" => tr("No games match these filters."),
        "empty-category" => {
            tr("This collection is empty. Choose \"Add to collection\" in the menu of a game.")
        }
        "no-hidden" => tr("No hidden games."),
        "playlist-empty" => tr("No games match this playlist."),
        _ => tr("Nothing here yet."),
    };
    if note.is_empty() {
        head
    } else {
        format!("{head}\n\n{note}")
    }
}

/// `Library.empty-action-label`: the word on the button of the empty state, by `Library.empty-action`; "" for no action.
pub fn empty_action_label(action: &str) -> String {
    match action {
        "" => String::new(),
        "library.clear-filters" => tr("Clear filters"),
        _ => tr("Continue"),
    }
}

/// `Search.count-text`: the count above the results; "" until something is typed.
pub fn search_count_text(query: &str, results: i64) -> String {
    if query.trim().is_empty() {
        String::new()
    } else {
        games_count(results)
    }
}

/// `Search.empty-text`: what the page says when it has no result.
pub fn search_empty_text(query: &str) -> String {
    if query.trim().is_empty() {
        tr("Search your games by name.")
    } else {
        tr("No games match.")
    }
}

/// `GamePage.beat-main-text`, `beat-extras-text`, `beat-all-text`: hours to beat a game as a whole number, "1 h" at the least
/// ("14 h" for 14.5 and 22.0, "1 h" for 0.5); "" when the hours are not known (0 or less).
pub fn beat_hours_text(h: f64) -> String {
    if h <= 0.0 {
        String::new()
    } else if h.round() < 1.0 {
        format!("1 {}", tr("h"))
    } else {
        format!("{} {}", h.round(), tr("h"))
    }
}

/// `GamePage.empty-note`: what the page says where nothing is known about the game yet.
pub fn game_empty_note(busy: bool, allowed: bool) -> String {
    if busy {
        tr("Looking it up\u{2026}")
    } else if allowed {
        tr("Nobody has described this game yet.")
    } else {
        tr(
            "More about this game can come from the internet: its description, how well it runs, players, reviews, news and a trailer. \u{201c}Get details online\u{201d} in Options looks it up.",
        )
    }
}

#[cfg(test)]
#[path = "ui_words_tests.rs"]
mod tests;

/// `Game.hours-text`: hours played for the end of a row, "9.5 h", "12 min", "0 h" for a game never run (under 30 s);
/// "" when nobody knows (negative). It is not `playtime-text`: that one has no words under a minute.
pub fn hours_text(playtime_s: i64) -> String {
    if playtime_s < 0 {
        String::new()
    } else if (30..3600).contains(&playtime_s) {
        format!("{} {}", (playtime_s as f64 / 60.0).round(), tr("min"))
    } else if playtime_s < 360_000 {
        let tenths = (playtime_s as f64 / 360.0).round() as i64;
        if tenths % 10 == 0 {
            format!("{} {}", tenths / 10, tr("h"))
        } else {
            format!("{}.{} {}", tenths / 10, tenths % 10, tr("h"))
        }
    } else {
        format!("{} {}", (playtime_s as f64 / 3600.0).round(), tr("h"))
    }
}

/// `RunningInfo.uptime-text` (1.49): how long a game has been running: "12 min", "1 h 12 min", "3 h"; "" under a minute.
pub fn uptime_text(secs: i64) -> String {
    let min = secs / 60;
    match (min / 60, min % 60) {
        _ if min < 1 => String::new(),
        (0, m) => format!("{m} {}", tr("min")),
        (h, 0) => format!("{h} {}", tr("h")),
        (h, m) => format!("{h} {} {m} {}", tr("h"), tr("min")),
    }
}

/// `Game.second-line`: what starts the game. The `subtitle` has the hours in it, or a word about a game that cannot be
/// started; when the hours are known and the subtitle starts with the runner, the runner alone.
pub fn game_second_line(playtime_s: i64, runner_label: &str, subtitle: &str) -> String {
    if playtime_s >= 0 && !runner_label.is_empty() && subtitle.starts_with(runner_label) {
        runner_label.to_string()
    } else {
        subtitle.to_string()
    }
}

/// `Game.last-text`: when the game was played last; "Last played \u{2014}" where nobody knows.
pub fn game_last_text(last_played_text: &str) -> String {
    if last_played_text.is_empty() || last_played_text == "Unknown" {
        format!("{} \u{2014}", tr("Last played"))
    } else {
        last_played_text.to_string()
    }
}

/// `Channel.count-text`: the count line of a collection in the list of collections: "No games yet", "1 game", "N games".
pub fn collection_count_text(n: i64) -> String {
    if n == 0 {
        tr("No games yet")
    } else {
        games_count(n)
    }
}

/// One field of the game page list as the detail words read it: (key, label, state, text).
pub type DetailField<'a> = (&'a str, &'a str, &'a str, &'a str);

/// `GameDetail.about`, `about-label`, `size-text` out of the field list: the description and the size on disk count
/// only when their field is in the "value" state; the label is the field's own, or "About" when it has none.
pub fn detail_words(fields: &[DetailField]) -> (String, String, String) {
    let of = |k: &str| fields.iter().find(|f| f.0 == k);
    let value = |f: Option<&DetailField>| {
        f.filter(|f| f.2 == "value")
            .map(|f| f.3.to_string())
            .unwrap_or_default()
    };
    let label = of("short_description")
        .map(|f| f.1.to_string())
        .filter(|l| !l.is_empty())
        .unwrap_or_else(|| tr("About"));
    (
        value(of("short_description")),
        label,
        value(of("disk_size")),
    )
}

/// `Field.badge`: the fact as the words of a small badge: the ProtonDB tier and the runner as their text, the reviews and
/// the Deck verdict with their label in front ("Reviews Very positive"); "" for any other fact. (Upper case is the theme's.)
pub fn badge_text(key: &str, label: &str, text: &str) -> String {
    match key {
        "protondb_tier" | "runner" => text.to_string(),
        "reviews" | "deck" => format!("{label} {text}"),
        _ => String::new(),
    }
}

/// `GameDetail.source-text`: the runner and the size as one line ("Wine, 12.4 GB"), either alone, or "".
pub fn source_line(runner_label: &str, size: &str) -> String {
    let comma = if !runner_label.is_empty() && !size.is_empty() {
        ", "
    } else {
        ""
    };
    format!("{runner_label}{comma}{size}")
}

/// The label of the first action of `Actions.game`: "Back to the game" while the game runs, else "Play".
pub fn play_label(running: bool) -> &'static str {
    if running { "Back to the game" } else { "Play" }
}

/// `GamePage.play-label` (1.49): the word of the button that starts a game: the label of its first action, but "Continue" where that
/// says "Play" and the game has been played before.
pub fn play_word(running: bool, played: bool) -> &'static str {
    if played && !running {
        "Continue"
    } else {
        play_label(running)
    }
}

/// `ActionItem.group` of the n-th action of `Actions.game`: the first (Play, or Back to the game) is the one "primary", the
/// others are "main".
pub fn game_action_group(at: usize) -> &'static str {
    if at == 0 { "primary" } else { "main" }
}

/// `Actions.invoke`: whether an action is refused because the list it came from shows it greyed. `list` holds (id, enabled).
pub fn invoke_refused(list: &[(&str, bool)], id: &str) -> bool {
    list.iter().any(|(i, enabled)| *i == id && !enabled)
}

/// `GamePage.sub-lines`: for each wanted key the index of the first fact with that key (None = empty slot).
pub fn slot_indexes(wanted: &[&str], have: &[&str]) -> Vec<Option<usize>> {
    wanted
        .iter()
        .map(|k| have.iter().position(|h| h == k))
        .collect()
}

/// `Channels.group-detail`: the games of the chosen channel; "" when the group has no channel.
pub fn group_detail_text(count: Option<i64>) -> String {
    count.map(games_count).unwrap_or_default()
}

/// `Collection.enabled`: a list of hidden games with no game is not to be opened.
pub fn collection_enabled(kind: &str, count: usize) -> bool {
    !(kind == "hidden" && count == 0)
}

// ---- the panels of a channel (`ChannelItem.badge`, `title`, `face`, `figure-id`, `Channel.empty-label`, `Profile.games-line`)

/// `ChannelItem.badge`: the small line above a game panel: "Playing now" while it runs, else its runner; "" without a game.
pub fn panel_badge(has_game: bool, running: bool, runner_label: &str) -> String {
    if !has_game {
        String::new()
    } else if running {
        tr("Playing now")
    } else {
        runner_label.to_string()
    }
}

/// `ChannelItem.title`: the big line of a panel; for "last" "Play <label>" (or the label, or "Nothing played yet").
pub fn panel_title(kind: &str, has_game: bool, label: &str) -> String {
    if kind != "last" {
        label.to_string()
    } else if has_game {
        format!("{} {}", tr("Play"), label)
    } else if !label.is_empty() {
        label.to_string()
    } else {
        tr("Nothing played yet")
    }
}

/// `ChannelItem.detail` of a category, a source or a group with no line of its own: "N games" (or "1 game"), a dash while
/// the count is not known. Other kinds keep what they have.
pub fn panel_detail(kind: &str, detail: &str, has_count: bool, count: i64) -> String {
    if !detail.is_empty() || !matches!(kind, "category" | "source" | "group") {
        return detail.to_string();
    }
    if has_count {
        format!(
            "{count} {}",
            if count == 1 { tr("game") } else { tr("games") }
        )
    } else {
        "\u{2014}".to_string()
    }
}

/// `ChannelItem.face`: "cover" | "art" | "tile" | "text" | "sign" (see api.slint).
pub fn panel_face(
    kind: &str,
    has_game: bool,
    game_has_cover: bool,
    has_art: bool,
    art_full: bool,
) -> &'static str {
    if kind == "game" && has_game && game_has_cover {
        "cover"
    } else if has_art && (kind == "game" || kind == "last" || art_full) {
        "art"
    } else if has_art && (kind == "category" || kind == "source") {
        "tile"
    } else if kind == "profile" || kind == "tip" {
        "text"
    } else {
        "sign"
    }
}

/// `ChannelItem.figure-id`: the id of a "figure:<id>" panel without its prefix; "" for any other id.
pub fn figure_id(id: &str) -> String {
    id.strip_prefix("figure:").unwrap_or_default().to_string()
}

/// `Channel.empty-label` and `empty-detail`: what to say when a channel has nothing, or is still being read.
pub fn channel_empty_words(loading: bool, reason: &str) -> (String, String) {
    let (l, d) = if loading {
        ("One moment", "This row is being read.")
    } else {
        match reason {
            "no-games" => ("No games yet", "Games that you add to Lutris stand here."),
            "no-favourites" => (
                "No favourites yet",
                "Press Start on a game and make it a favourite. It stands here from then on.",
            ),
            "no-categories" => (
                "No collections yet",
                "Put your games into collections, and each one gets a panel here.",
            ),
            "nothing-running" => (
                "Nothing is running",
                "A game that is running stands here, so that you can go back to it.",
            ),
            _ => ("Nothing here yet", "This row is empty for now."),
        }
    };
    (tr(l), tr(d))
}

/// `AvatarPreset.tone`: the tiles of the look list alternate blue and pink.
pub fn preset_tone(index: usize) -> &'static str {
    if index % 2 == 1 { "pink" } else { "blue" }
}

/// One fact of the profile as the lines read it: (key, text, state).
pub type ProfileFact<'a> = (&'a str, &'a str, &'a str);

/// `Profile.games-line` and `last-line` out of the facts: a fact counts when it is among the first eight, has a text and
/// is neither "unknown" nor "loading"; "" for a line whose fact does not count.
pub fn profile_lines(facts: &[ProfileFact]) -> (String, String) {
    let known = |k: &str| {
        facts
            .iter()
            .take(8)
            .find(|f| f.0 == k)
            .filter(|f| !f.1.is_empty() && f.2 != "unknown" && f.2 != "loading")
            .map(|f| f.1)
    };
    (
        known("games")
            .map(|t| format!("{t} {}", tr("games")))
            .unwrap_or_default(),
        known("last-played")
            .map(|t| format!("{} {t}", tr("Played")))
            .unwrap_or_default(),
    )
}

// ---- the values of a settings form (`FormRow.shown`, `note`, `has-value`, `side-text`, `can-reset`, `opens`, `Pair.shown`, `Form.brief`)

/// A number the way a theme's `"" + number` wrote it: Slint takes the number as an f32 below 2^24 and prints the
/// shortest text that reads back ("1", "0.5", "-0"), else the f64.
pub fn number_text(n: f64) -> String {
    if n.abs() < 16_777_216.0 {
        format!("{}", n as f32)
    } else {
        format!("{n}")
    }
}

/// Six bullets: a secret row that has a value.
pub const SECRET_SET: &str = "\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}";
/// Four bullets: the value of a secret pair.
pub const SECRET_PAIR: &str = "\u{2022}\u{2022}\u{2022}\u{2022}";

/// What a form row says about itself, for the words of its value. The label of the choice at `selected` is `None`
/// when `selected` is outside the choices.
#[derive(Default, Clone, Debug)]
pub struct RowFacts<'a> {
    /// the row kind
    pub kind: &'a str,
    /// its label
    pub label: &'a str,
    /// its help text
    pub help: &'a str,
    /// its text value
    pub text: &'a str,
    /// the unit after a number
    pub unit: &'a str,
    /// its number
    pub num: f64,
    /// its on/off value
    pub flag: bool,
    /// no value set
    pub unset: bool,
    /// a secret is stored
    pub secret_set: bool,
    /// label of the chosen choice
    pub choice_label: Option<&'a str>,
    /// how many pairs
    pub pairs: usize,
    /// the badge
    pub badge: &'a str,
    /// value comes from elsewhere
    pub inherited: bool,
    /// where from
    pub inherited_from: &'a str,
    /// not greyed out
    pub enabled: bool,
    /// how many choices
    pub choices: usize,
}

/// `FormRow.shown`: the value of the row as a line of text.
pub fn row_shown(r: &RowFacts) -> String {
    if r.unset {
        "\u{2014}".to_string()
    } else if r.kind == "toggle" {
        tr(if r.flag { "On" } else { "Off" })
    } else if r.kind == "secret" {
        if r.secret_set {
            SECRET_SET.to_string()
        } else {
            tr("Not set")
        }
    } else if r.kind == "choice" && r.choice_label.is_some() {
        r.choice_label.unwrap_or_default().to_string()
    } else if r.kind == "pairs" {
        if r.pairs == 0 {
            tr("None")
        } else {
            r.pairs.to_string()
        }
    } else if r.text.is_empty() && (r.kind == "number" || r.kind == "slider") {
        format!("{}{}", number_text((r.num * 100.0).round() / 100.0), r.unit)
    } else {
        r.text.to_string()
    }
}

/// So many letters of a path stand beside the name of its row.
const PATH_LETTERS: usize = 44;

/// `FormRow.shown` of a longer path (1.49): its end, which is what tells it from the others, "…/Blue Harbor/game.exe". `FormRow.text`
/// has all of it. Anything that is no path comes as it is, a command with its options too.
pub fn path_end(t: &str) -> String {
    let path = t.starts_with('/') || t.starts_with("~/");
    // a space and then another path, an option, a field, words in quotes or NAME=value: a command. A dash between two words may stand in the
    // name of a folder
    let letter = |c: char| c.is_ascii_alphanumeric();
    let command = t.match_indices(' ').any(|(i, _)| {
        let word = t[i + 1..].split(' ').next().unwrap_or_default();
        let named = |n: &str| !n.is_empty() && n.chars().all(|c| c == '_' || letter(c));
        word.starts_with(['/', '"'])
            || word.starts_with("~/")
            || word
                .strip_prefix(['-', '%'])
                .is_some_and(|o| o.starts_with(|c| c == '-' || letter(c)))
            || word.split_once('=').is_some_and(|(n, _)| named(n))
    });
    let parts: Vec<&str> = t.split('/').filter(|p| !p.is_empty()).collect();
    if !path || command || parts.len() < 2 || t.chars().count() <= PATH_LETTERS {
        return t.to_string();
    }
    let mut end = String::new();
    for p in parts.iter().rev() {
        if !end.is_empty() && end.chars().count() + p.chars().count() + 3 > PATH_LETTERS {
            break;
        }
        end = if end.is_empty() {
            (*p).to_string()
        } else {
            format!("{p}/{end}")
        };
    }
    format!("\u{2026}/{end}")
}

/// `FormRow.has-value`: the row has a value to show (not a heading, a button, a link or a line of text).
pub fn row_has_value(r: &RowFacts) -> bool {
    match r.kind {
        "section" | "button" | "link" | "info" | "" => false,
        // a choice row with nothing chosen and no text of its own is a menu of actions (Add a place,
        // a layout profile): the panel heads it with its label and help, not an empty "Current setting".
        // One that was just reset or that inherits is a setting all the same: its note needs that place
        "choice" => r.choice_label.is_some() || !r.text.is_empty() || r.unset || r.inherited,
        _ => true,
    }
}

/// `Pair.note`'s words for a source ("runner", "system" or any other word as it is).
fn source_text(source: &str) -> String {
    match source {
        "runner" => tr("From the runner's settings"),
        "system" => tr("From the global launch options"),
        other => other.to_string(),
    }
}

/// `FormRow.note`: the badge, else where an inherited value comes from.
pub fn row_note(r: &RowFacts) -> String {
    if !r.badge.is_empty() {
        r.badge.to_string()
    } else if !r.inherited {
        String::new()
    } else {
        match r.inherited_from {
            "runner" | "system" => source_text(r.inherited_from),
            _ => tr("Default"),
        }
    }
}

/// `FormRow.side-text`: the words of the help column: an info row's label, text and help, else the row's help.
pub fn row_side_text(r: &RowFacts) -> String {
    if r.kind == "info" {
        let mut s = r.label.to_string();
        if !r.text.is_empty() && !r.label.is_empty() {
            s.push('\n');
        }
        s.push_str(r.text);
        if !r.help.is_empty() {
            s.push_str("\n\n");
            s.push_str(r.help);
        }
        s
    } else {
        r.help.to_string()
    }
}

/// `FormRow.can-reset`: X may put the row back to what it inherits.
pub fn row_can_reset(r: &RowFacts) -> bool {
    r.enabled
        && !r.inherited
        && !r.unset
        && row_has_value(r)
        && r.kind != "readonly"
        && r.kind != "pairs"
}

/// `FormRow.opens`: what A does on the row: "choices" opens the row's own list, "picker" asks the host to open the
/// app's picker (the choices of the organize page), "" does the ordinary thing for the kind.
pub fn row_opens(kind: &str, choices: usize, organize: bool) -> &'static str {
    if kind == "pairs" {
        "choices"
    } else if (kind == "choice" || kind == "multichoice") && choices > 0 {
        if organize { "picker" } else { "choices" }
    } else {
        ""
    }
}

/// `Pair.shown`: the value of a pair; a secret one is four bullets.
pub fn pair_shown(secret: bool, value: &str) -> String {
    if secret {
        SECRET_PAIR.to_string()
    } else {
        value.to_string()
    }
}

/// `Pair.note`: where an inherited pair comes from; "" for the game's own.
pub fn pair_note(inherited: bool, source: &str) -> String {
    if inherited {
        source_text(source)
    } else {
        String::new()
    }
}

/// `Form.brief`: the words that stand on the page list: the default text of the first row, "" for no row.
pub fn form_brief(first_default_text: Option<&str>) -> String {
    first_default_text.unwrap_or("").to_string()
}

/// `Form.style`: how a theme draws the form. "layout" = the controller layout (Settings whose first page is `controllers-layout`, and every
/// `properties:layout:<key>` form), "properties" = drawn like a game's launch options (`properties:global`), "" = the generic form.
pub fn form_style(id: &str, first_page_id: &str) -> &'static str {
    if id.starts_with("properties:layout:")
        || (id == "settings" && first_page_id == "controllers-layout")
    {
        "layout"
    } else if id == "properties:global" {
        "properties"
    } else {
        ""
    }
}

/// `Form.nested`: the page list is a list of groups whose pages open as children (Settings whose first page icon is "child").
pub fn form_nested(id: &str, first_page_icon: &str) -> bool {
    id == "settings" && first_page_icon == "child"
}

/// `Form.setting-count` and `button-count` of the rows of the current page, from their kinds: the rows that are not info, readonly or
/// section, and the rows whose kind is button.
pub fn form_counts<'a>(kinds: impl IntoIterator<Item = &'a str>) -> (i32, i32) {
    let (mut settings, mut buttons) = (0, 0);
    for k in kinds {
        if !matches!(k, "info" | "readonly" | "section") {
            settings += 1;
        }
        if k == "button" {
            buttons += 1;
        }
    }
    (settings, buttons)
}

/// The page that `Forms.set-page-id(">")` (`d` = 1) or `("<")` (`d` = -1) goes to on a form that is not Settings: one page on, clamped,
/// no wrap. None when there is no such page.
pub fn form_shift_page(page: i32, count: usize, d: i32) -> Option<usize> {
    let i = i64::from(page) + i64::from(d);
    (d != 0 && i >= 0 && (i as usize) < count).then_some(i as usize)
}

// ---- the look page (`Themes.step-font-scale`, `step-motion-scale`, `font-scale-text`, `motion-scale-text`)

/// The new text size after `dir` (+1/-1) steps of 0.1: 0.8 to 1.6; `wrap` goes round from the top to 0.8.
pub fn step_font_scale(cur: f64, dir: i32, wrap: bool) -> f64 {
    let s = ((cur + f64::from(dir) * 0.1) * 10.0).round() / 10.0;
    if s > 1.61 {
        if wrap { 0.8 } else { 1.6 }
    } else {
        s.max(0.8)
    }
}

/// The new movement after `dir` steps of 0.25: 0 to 2; `wrap` goes round from the top to 0 (off).
pub fn step_motion_scale(cur: f64, dir: i32, wrap: bool) -> f64 {
    let s = ((cur + f64::from(dir) * 0.25) * 4.0).round() / 4.0;
    if s > 2.01 {
        if wrap { 0.0 } else { 2.0 }
    } else {
        s.max(0.0)
    }
}

/// `Themes.font-scale-text`: "100 %".
pub fn font_scale_text(scale: f64) -> String {
    format!("{} %", number_text((scale * 100.0).round()))
}

/// `Themes.motion-scale-text`: "Off" at 0, else "100 %".
pub fn motion_scale_text(scale: f64) -> String {
    if scale == 0.0 {
        tr("Off")
    } else {
        font_scale_text(scale)
    }
}

/// `PadTest.l-mag` and `r-mag`: how far a stick is pushed, as the page drew it (the maths of the interpreter: f64, then the property's f32).
pub fn stick_magnitude(x: f32, y: f32) -> f32 {
    let (x, y) = (f64::from(x), f64::from(y));
    (x * x + y * y).sqrt() as f32
}

/// `Music.nudge-volume`: the volume after `dir` steps of 0.05, kept between 0 and 1.
pub fn nudged_volume(volume: f64, dir: i32) -> f64 {
    (volume + f64::from(dir) * 0.05).clamp(0.0, 1.0)
}

// ---- the browser's bar, the sessions page, the achievements, the panels, the extensions and the splash

/// `Browser.zoom-text`: "" while the zoom is not known or is 100 % (within 0.004), else the rounded percent and "%"
/// ("125%"). The percent is worked out on an `f32` and rounded away from zero, as Slint's `Math.round(zoom * 100)` does.
pub fn zoom_text(zoom: f32) -> String {
    if zoom > 0.0 && (zoom - 1.0).abs() > 0.004 {
        format!("{}%", (zoom * 100.0).round() as i64)
    } else {
        String::new()
    }
}

/// The thin-spaced middle dot between the parts of a second line of the sessions page.
const THIN_DOT: &str = "\u{2009}\u{b7}\u{2009}";

/// `FrameGame.second`: "Recording" while one of its sessions is, else "3 sessions", a thin dot and when the newest was recorded.
pub fn frame_game_second(live: bool, count: i64, when: &str) -> String {
    if live {
        return tr("Recording");
    }
    let n = if count == 1 {
        tr("1 session")
    } else {
        format!("{count} {}", tr("sessions"))
    };
    format!("{n}{THIN_DOT}{when}")
}

/// `FrameSession.second`: "Recording" or when it was recorded, then a thin dot and how long it ran when that is known.
pub fn frame_session_second(live: bool, when: &str, length: &str) -> String {
    let first = if live {
        tr("Recording")
    } else {
        when.to_string()
    };
    if length.is_empty() {
        first
    } else {
        format!("{first}{THIN_DOT}{length}")
    }
}

/// `FrameGame.fps-text` and `FrameSession.fps-text`: the frame rate, or an en dash while it is not read.
pub fn frame_fps_text(fps: &str) -> String {
    if fps.is_empty() {
        "\u{2013}".to_string()
    } else {
        fps.to_string()
    }
}

/// `FrameGame.header`: the page's header while a game is open: "Title", an en-space, a middle dot, an en-space and "3 sessions".
pub fn frame_game_header(title: &str, count: i64) -> String {
    let word = if count == 1 {
        tr("session")
    } else {
        tr("sessions")
    };
    format!("{title}\u{2002}\u{b7}\u{2002}{count} {word}")
}

/// `Frames.empty-text`: what the page with no session says: the note when the host has one, else how to record.
pub fn frames_empty_text(note: &str) -> String {
    if note.is_empty() {
        tr(
            "Turn on PresentMon and \"Record play sessions\" in a game's launch options, then play. The recording shows up here.",
        )
    } else {
        note.to_string()
    }
}

/// `AchievementItem.shown-name`: "Hidden" while a hidden one is locked, else its name.
pub fn achievement_shown_name(hidden: bool, unlocked: bool, name: &str) -> String {
    if hidden && !unlocked {
        tr("Hidden")
    } else {
        name.to_string()
    }
}

/// `AchievementItem.shown-description`: nothing while a hidden one is locked, else its description.
pub fn achievement_shown_description(hidden: bool, unlocked: bool, description: &str) -> String {
    if hidden && !unlocked {
        String::new()
    } else {
        description.to_string()
    }
}

/// `Achievements.summary`: "3 of 12 unlocked".
pub fn achievements_summary(unlocked: i64, total: i64) -> String {
    format!("{unlocked} {} {total} {}", tr("of"), tr("unlocked"))
}

/// `Achievements.empty-text`: what the page says when no achievement is known.
pub fn achievements_empty_text() -> String {
    tr("No achievements are known.")
}

/// `PanelRow.shown`: what the row says as its text or value: a bar reads as the percent it fills, or an em dash when it
/// has no maximum; every other kind says its `text`.
pub fn panel_row_shown(kind: &str, text: &str, num: f32, max: f32) -> String {
    if kind != "bar" {
        text.to_string()
    } else if max > 0.0 {
        format!("{} %", number_text((100.0 * num / max).round() as f64))
    } else {
        "\u{2014}".to_string()
    }
}

/// `PanelRow.pressable`: a link or a button that is enabled.
pub fn panel_row_pressable(kind: &str, enabled: bool) -> bool {
    enabled && (kind == "link" || kind == "button")
}

/// `Panel.source` as the page's byline: the extension, nothing for the host's own panels.
pub fn panel_byline(source: &str) -> String {
    if source == "core" {
        String::new()
    } else {
        source.to_string()
    }
}

/// `ExtensionInfo.state-text`: what an extension's state is called; a state nobody named is said as it is.
pub fn extension_state_text(state: &str) -> String {
    match state {
        "needs-consent" => tr("Needs your permission"),
        "running" => tr("Running"),
        "idle" => tr("On"),
        "disabled" => tr("Off"),
        "crashed" => tr("Stopped after a crash"),
        "incompatible" => tr("Not compatible"),
        "error" => tr("Error"),
        s => s.to_string(),
    }
}

/// `ExtensionInfo.action-text` of an extension that is switched on and off (1.62).
pub fn extension_action_text(enabled: bool) -> String {
    match enabled {
        true => tr("Turn off"),
        false => tr("Turn on"),
    }
}

/// `ExtensionInfo.second-line`: the state's text, a comma and what needs attention when something does.
pub fn extension_second_line(state: &str, attention: &str) -> String {
    let t = extension_state_text(state);
    if attention.is_empty() {
        t
    } else {
        format!("{t}, {attention}")
    }
}

/// `ExtensionInfo.details`: the state's text, then its summary, then "It may:" and the first six things it may do, one
/// under the other.
pub fn extension_details(state: &str, summary: &str, permissions: &[String]) -> String {
    let mut s = extension_state_text(state);
    if !summary.is_empty() {
        s.push_str("\n\n");
        s.push_str(summary);
    }
    if !permissions.is_empty() {
        s.push_str("\n\n");
        s.push_str(&tr("It may:"));
        for p in permissions.iter().take(6) {
            s.push('\n');
            s.push_str(p);
        }
    }
    s
}

/// `Extensions.empty-text`: the host's note when it has one, else where one comes from (the host is on; the page's
/// title already says there are none) or that extensions are switched off.
pub fn extensions_empty_text(note: &str, host_state: &str) -> String {
    if !note.is_empty() {
        note.to_string()
    } else if host_state == "on" || host_state.is_empty() {
        tr("Put an extension in ~/.local/share/lutris-console/extensions and it shows up here.")
    } else {
        tr("Extensions are switched off.")
    }
}

/// The second line of the Extensions tile (1.47): how many extensions are installed.
pub fn extensions_count_text(count: usize) -> String {
    match count {
        0 => tr("None installed"),
        1 => tr("1 installed"),
        n => tr("{n} installed").replace("{n}", &n.to_string()),
    }
}

/// `SplashInfo.line`: the sentence under the game's name on the launch splash: what the host says, else "Still starting..."
/// once the launch is slow, else "Starting..." (1.53: never nothing while a start goes on). Nothing without a splash.
pub fn splash_line(message: &str, slow: bool, active: bool) -> String {
    if !message.is_empty() {
        message.to_string()
    } else if slow {
        tr("Still starting...")
    } else if active {
        tr("Starting...")
    } else {
        String::new()
    }
}

/// `ChannelItem.line` of the game played last (1.53): "Playing now", else when it was played and for how long,
/// "Played yesterday, 12 h played"; "" when nothing is known. Both texts are the game's own.
pub fn home_line(running: bool, last_played_text: &str, playtime_text: &str) -> String {
    if running {
        return tr("Playing now");
    }
    let time = if playtime_text.is_empty() {
        String::new()
    } else {
        format!("{playtime_text} {}", tr("played"))
    };
    let parts: Vec<&str> = [last_played_text, &time]
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect();
    parts.join(", ")
}

/// `Game.played-line`: the time played as a page of collections says it: the playtime text, else the hours and "played".
pub fn game_played_line(playtime_text: &str, hours_text: &str) -> String {
    if !playtime_text.is_empty() {
        playtime_text.to_string()
    } else if !hours_text.is_empty() {
        format!("{hours_text} {}", tr("played"))
    } else {
        String::new()
    }
}

/// `ManagedItem.count-text`, `Collection.count-text`, `Section.count-text`: an em dash while the count is not known,
/// else "1 game" or "N games".
pub fn count_or_dash(count: i64, has_count: bool) -> String {
    if has_count {
        games_count(count)
    } else {
        "\u{2014}".to_string()
    }
}

/// `Collection.kind-text`: "Smart playlist", "Built in" or "Collection".
pub fn collection_kind_text(kind: &str, builtin: bool) -> String {
    if kind == "playlist" {
        tr("Smart playlist")
    } else if builtin {
        tr("Built in")
    } else {
        tr("Collection")
    }
}

/// `ManagedItem.flag-text`: the flag's label, a colon and On or Off; "" when the item has no flag.
pub fn managed_flag_text(flag_label: &str, flag: bool) -> String {
    if flag_label.is_empty() {
        String::new()
    } else {
        format!("{flag_label}: {}", if flag { tr("On") } else { tr("Off") })
    }
}

/// `DialogSpec.progress-text`: the progress as a percent ("42%"); "" when it is below 0.
pub fn dialog_progress_text(progress: f32) -> String {
    if progress < 0.0 {
        String::new()
    } else {
        format!("{}%", (progress * 100.0).round() as i64)
    }
}

/// `Music.volume-text`: the volume as a percent with a space before the sign ("65 %").
pub fn music_volume_text(volume: f32) -> String {
    format!("{} %", (volume * 100.0).round() as i64)
}

/// `Music.empty-text`: what stands where the playlists would be when there are none.
pub fn music_empty_text(lists_available: bool) -> String {
    if lists_available {
        tr("No playlists.")
    } else {
        tr("This player does not give out its playlists. The keys on the left work all the same.")
    }
}

/// `IntroItem.line`: the title, "by" and the maker, the detail and "in use", each after a dot with three spaces round it.
pub fn intro_line(title: &str, by: &str, detail: &str, on: bool) -> String {
    let dot = "   \u{00b7}   ";
    let mut s = title.to_string();
    if !by.is_empty() {
        s.push_str(&format!("{dot}{} {by}", tr("by")));
    }
    if !detail.is_empty() {
        s.push_str(&format!("{dot}{detail}"));
    }
    if on {
        s.push_str(&format!("{dot}{}", tr("in use")));
    }
    s
}

/// `GamePage.start-line`: the label of the first action and the game's name ("Play Hades"); the name alone with no action.
pub fn start_line(action_label: &str, game_name: &str) -> String {
    format!("{action_label} {game_name}")
}

/// `GamePage.start-second`: the hours and when the game was last played, two dots apart; the last play alone when nothing
/// was played.
pub fn start_second(playtime_s: i64, playtime_text: &str, last_text: &str) -> String {
    if playtime_s > 0 {
        format!("{playtime_text}  \u{b7}  {last_text}")
    } else {
        last_text.to_string()
    }
}

// ---- the filter's counts and the rows of a list of games (`Facet.chosen-count`, `Presets.active-name`, `Library.rows`)

/// `Facet.chosen-count`: how many values of a facet are chosen (include or exclude). `state` is the value's own
/// `FacetValue.state`, "" meaning it follows `active`. A ranged facet, and a facet no chip filters on, has 0.
pub fn facet_chosen_count<'a>(
    ranged: bool,
    has_chip: bool,
    values: impl IntoIterator<Item = (&'a str, bool)>,
) -> i32 {
    if ranged || !has_chip {
        return 0;
    }
    values
        .into_iter()
        .filter(|(state, active)| {
            let st = if !state.is_empty() {
                *state
            } else if *active {
                "include"
            } else {
                "off"
            };
            st != "off"
        })
        .count() as i32
}

/// `Presets.active-name`: the name of the preset `active_id` names; "" when there is none.
pub fn active_preset_name(active_id: &str, items: &[(&str, &str)]) -> String {
    if active_id.is_empty() {
        return String::new();
    }
    items
        .iter()
        .find(|(id, _)| *id == active_id)
        .map(|(_, name)| name.to_string())
        .unwrap_or_default()
}

/// `LibraryRow`: one row of the games list (a group's name row, or a game).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LibRow {
    /// the name row of group `group`
    pub heading: bool,
    /// the group, -1 for the ungrouped list
    pub group: i32,
    /// the game in that group (or in `Library.games`), -1 on a name row
    pub at: i32,
}

/// `Library.rows`: every row of the list as a theme shows it. `group_lens` holds the games of each group; the list
/// is grouped while there are groups (the host passes none for an ungrouped view), else `games_len` games.
pub fn library_rows(group_lens: &[usize], games_len: usize) -> Vec<LibRow> {
    if group_lens.is_empty() {
        return (0..games_len)
            .map(|i| LibRow {
                heading: false,
                group: -1,
                at: i as i32,
            })
            .collect();
    }
    let mut rows = Vec::with_capacity(group_lens.iter().map(|n| n + 1).sum());
    for (g, n) in group_lens.iter().enumerate() {
        rows.push(LibRow {
            heading: true,
            group: g as i32,
            at: -1,
        });
        rows.extend((0..*n).map(|i| LibRow {
            heading: false,
            group: g as i32,
            at: i as i32,
        }));
    }
    rows
}

/// Row `i` of `library_rows(group_lens, games_len)`, worked out without making the list (a step of the cursor asks
/// for one row).
pub fn library_row_at(group_lens: &[usize], games_len: usize, i: usize) -> Option<LibRow> {
    if group_lens.is_empty() {
        return (i < games_len).then_some(LibRow {
            heading: false,
            group: -1,
            at: i as i32,
        });
    }
    let mut left = i;
    for (g, n) in group_lens.iter().enumerate() {
        if left == 0 {
            return Some(LibRow {
                heading: true,
                group: g as i32,
                at: -1,
            });
        }
        if left <= *n {
            return Some(LibRow {
                heading: false,
                group: g as i32,
                at: (left - 1) as i32,
            });
        }
        left -= n + 1;
    }
    None
}

/// `Library.selected-row`: where the app's own selection stands in `library_rows`.
pub fn selected_row(
    group_lens: &[usize],
    selected_index: i64,
    section_index: i64,
    in_section: i64,
) -> i32 {
    if group_lens.is_empty() {
        return selected_index as i32;
    }
    if section_index < 0 {
        return 0;
    }
    let before: usize = group_lens
        .iter()
        .take(section_index as usize)
        .map(|n| n + 1)
        .sum();
    (before as i64 + 1 + in_section.max(0)) as i32
}

/// What `Library.select-row(i)` asks of the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowPick {
    /// a name row, or a row that is not there
    Nothing,
    /// game `i` of `Library.games`
    Game(usize),
    /// game `at` of group `group`
    InGroup {
        /// the group
        group: usize,
        /// the game in that group
        at: usize,
    },
}

/// `Library.select-row`: the row's meaning, from `library_rows`.
pub fn row_pick(row: Option<LibRow>) -> RowPick {
    match row {
        None => RowPick::Nothing,
        Some(r) if r.heading => RowPick::Nothing,
        Some(r) if r.group < 0 => RowPick::Game(r.at.max(0) as usize),
        Some(r) => RowPick::InGroup {
            group: r.group as usize,
            at: r.at.max(0) as usize,
        },
    }
}

/// `Library.activate-collection`: what A on a collection does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activation {
    /// the hidden games with none in them
    Nothing,
    /// the page of the hidden games
    HiddenPage,
    /// open it as a list
    Open,
}

/// `Library.activate-collection`: what A does on a collection of this `kind` holding `count` games.
pub fn activate_collection(kind: &str, count: usize) -> Activation {
    if kind != "hidden" {
        Activation::Open
    } else if collection_enabled(kind, count) {
        Activation::HiddenPage
    } else {
        Activation::Nothing
    }
}

// ---- API 1.22: the leftover words (joins, counts with their noun, dashes, on/off words, the next mode)

/// `Rules.match-text`: an em dash while the count is being worked out (below 0), else "1 game" or "N games".
pub fn rules_match_text(count: i64) -> String {
    if count < 0 {
        "\u{2014}".to_string()
    } else {
        games_count(count)
    }
}

/// `Rules.title-text`: the playlist's name, or "New smart playlist" while it has none.
pub fn rules_title_text(name: &str) -> String {
    if name.is_empty() {
        tr("New smart playlist")
    } else {
        name.to_string()
    }
}

/// `Rules.sort-text`: "Playlist default" for no sort key, else the label of the sort that has that id (the first one when
/// none has: the theme took `Math.max(0, index)`); "" when the list is empty too.
pub fn rules_sort_text(sort: &str, sorts: &[(&str, &str)]) -> String {
    if sort.is_empty() {
        return tr("Playlist default");
    }
    let at = sorts.iter().position(|(id, _)| *id == sort).unwrap_or(0);
    sorts
        .get(at)
        .map(|(_, label)| (*label).to_string())
        .unwrap_or_default()
}

/// `Rules.limit-text`: "None" for no limit, else the number.
pub fn rules_limit_text(limit: i64) -> String {
    if limit == 0 {
        tr("None")
    } else {
        limit.to_string()
    }
}

/// `RuleNode.mode-text`: "Any of these", "None of these", and "All of these" for "all" and anything else.
pub fn rule_mode_text(mode: &str) -> String {
    match mode {
        "any" => tr("Any of these"),
        "none" => tr("None of these"),
        _ => tr("All of these"),
    }
}

/// `RuleNode.next-mode`: the mode A on a group sets: all, then any, then none, then all again.
pub fn rule_next_mode(mode: &str) -> &'static str {
    match mode {
        "all" => "any",
        "any" => "none",
        _ => "all",
    }
}

/// `RuleNode.line`: the mode words for a group, else the field and the operator side by side.
pub fn rule_line(kind: &str, mode: &str, field_label: &str, op_label: &str) -> String {
    if kind == "group" {
        rule_mode_text(mode)
    } else {
        format!("{field_label} {op_label}")
    }
}

/// `ManagedItem.side-text`: the count, then the detail, the flag and the summary (the summary after an empty line), each on
/// a line of its own when it is there; "" for the row with no id.
pub fn managed_side_text(
    id: &str,
    count_text: &str,
    detail: &str,
    flag_text: &str,
    summary: &str,
) -> String {
    if id.is_empty() {
        return String::new();
    }
    let mut s = count_text.to_string();
    for (lead, part) in [("\n", detail), ("\n", flag_text), ("\n\n", summary)] {
        if !part.is_empty() {
            s.push_str(lead);
            s.push_str(part);
        }
    }
    s
}

/// `Collection.side-text`: the kind, then the count on the next line, then the summary after an empty line.
pub fn collection_side_text(kind_text: &str, count_text: &str, summary: &str) -> String {
    let tail = if summary.is_empty() {
        String::new()
    } else {
        format!("\n\n{summary}")
    };
    format!("{kind_text}\n{count_text}{tail}")
}

/// `GamePage.fresh-text`: "N NEW"; "" when none is new.
pub fn news_fresh_text(fresh: i64) -> String {
    if fresh > 0 {
        format!("{fresh} {}", tr("NEW"))
    } else {
        String::new()
    }
}

/// `NewsItem.byline`: the date, then the source after a middle dot when there is one.
pub fn news_byline(date_text: &str, source: &str) -> String {
    if source.is_empty() {
        date_text.to_string()
    } else {
        format!("{date_text}  \u{b7}  {source}")
    }
}

/// `NewsItem.second`: the date, and "Hot" after it for a hot item that is not new.
pub fn news_second(date_text: &str, hot: bool, is_new: bool) -> String {
    if hot && !is_new {
        format!("{date_text}  \u{b7}  {}", tr("Hot"))
    } else {
        date_text.to_string()
    }
}

/// `NewsItem.flag-text`: "HOT" for a hot item, else "NEW" for a new one, else "".
pub fn news_flag_text(hot: bool, is_new: bool) -> String {
    if hot {
        tr("HOT")
    } else if is_new {
        tr("NEW")
    } else {
        String::new()
    }
}

/// `Library.sort-dir-text`: "Descending" or "Ascending".
pub fn sort_dir_text(desc: bool) -> String {
    if desc {
        tr("Descending")
    } else {
        tr("Ascending")
    }
}

/// `Library.sort-index`: the place of `id` in `ids`; -1 when it is not there.
pub fn index_of_id(ids: &[&str], id: &str) -> i32 {
    ids.iter().position(|x| *x == id).map_or(-1, |i| i as i32)
}

/// `Library.group-index`: the place of the group mode in `ids`, where "" and "none" are the same mode; -1 when it is not there.
pub fn group_index(ids: &[&str], group_by: &str) -> i32 {
    let none = |s: &str| s.is_empty() || s == "none";
    ids.iter()
        .position(|x| *x == group_by || (none(group_by) && none(x)))
        .map_or(-1, |i| i as i32)
}

/// A number as the theme drew it: rounded like `Math.round`, no decimals.
pub fn range_number_text(v: f32) -> String {
    format!("{}", crate::logo_draft::math_round(f64::from(v)) as i64)
}

/// The step of a ranged facet of dates (one day) and of durations (one hour), as the rule engine gives them. A number
/// or a rating steps by 1 or 0.1, so the step tells the kind of range; `lco-org` has a test that the engine keeps it.
pub const RANGE_STEP_DATE: f32 = 86_400.0;
pub const RANGE_STEP_DURATION: f32 = 3_600.0;

/// A short day of this place's clock, "18 Dec 2026", from unix seconds.
pub fn short_day_text(t: i64) -> String {
    // SAFETY: localtime_r only writes the struct it is given
    let tm = unsafe {
        let mut tm: nix::libc::tm = std::mem::zeroed();
        let t = t as nix::libc::time_t;
        nix::libc::localtime_r(&t, &mut tm);
        tm
    };
    let months = [
        tr("Jan"),
        tr("Feb"),
        tr("Mar"),
        tr("Apr"),
        tr("May"),
        tr("Jun"),
        tr("Jul"),
        tr("Aug"),
        tr("Sep"),
        tr("Oct"),
        tr("Nov"),
        tr("Dec"),
    ];
    let m = months[(tm.tm_mon.clamp(0, 11)) as usize].clone();
    format!("{} {m} {}", tm.tm_mday, tm.tm_year + 1900)
}

/// One end of a ranged facet in the words of its kind (`step` tells it): a day for dates, hours for durations, else the
/// rounded number.
pub fn range_end_text(v: f32, step: f32) -> String {
    if step == RANGE_STEP_DATE {
        short_day_text(f64::from(v).round() as i64)
    } else if step == RANGE_STEP_DURATION {
        hours_text(f64::from(v).round() as i64)
    } else {
        range_number_text(v)
    }
}

/// `Facet.chosen-text`: for a ranged facet "from \u{2013} to" when the range is narrowed, else ""; for the others "N chosen"
/// when something is chosen, else "".
pub fn facet_chosen_text(
    ranged: bool,
    min: f32,
    max: f32,
    cur_min: f32,
    cur_max: f32,
    step: f32,
    chosen_count: i64,
) -> String {
    if ranged {
        if cur_min > min || cur_max < max {
            format!(
                "{} \u{2013} {}",
                range_end_text(cur_min, step),
                range_end_text(cur_max, step)
            )
        } else {
            String::new()
        }
    } else if chosen_count > 0 {
        format!("{chosen_count} {}", tr("chosen"))
    } else {
        String::new()
    }
}

/// `Facet.min-down`, `min-up`, `max-down`, `max-up`: where the lower and the upper end of a range go after one step down and
/// up (a step is `step`, or 1 when it has none), kept inside the range and the ends apart.
pub fn range_ends(min: f32, max: f32, step: f32, cur_min: f32, cur_max: f32) -> [f32; 4] {
    let st = if step > 0.0 { step } else { 1.0 };
    let lo = |d: f32| min.max(cur_max.min(cur_min + d * st));
    let hi = |d: f32| max.min(cur_min.max(cur_max + d * st));
    [lo(-1.0), lo(1.0), hi(-1.0), hi(1.0)]
}

/// `FacetValue.shown-label`: "Unknown" for the value of the games without one, else its label.
pub fn facet_value_label(unknown: bool, label: &str) -> String {
    if unknown {
        tr("Unknown")
    } else {
        label.to_string()
    }
}

/// `FacetValue.count-text`, `Preset.count-text`: the bare number, or an em dash while it is not known.
pub fn plain_count_or_dash(count: i64, has_count: bool) -> String {
    if has_count {
        count.to_string()
    } else {
        "\u{2014}".to_string()
    }
}

/// `Presets.overwrite-text`: "Save the changes to" and the name of the active preset.
pub fn presets_overwrite_text(active_name: &str) -> String {
    format!("{} {active_name}", tr("Save the changes to"))
}

/// `ExtensionInfo.title-text`: the name, and two spaces and the version when it has one.
pub fn extension_title_text(name: &str, version: &str) -> String {
    if version.is_empty() {
        name.to_string()
    } else {
        format!("{name}  {version}")
    }
}

/// `Music.byline`: the artist and the album, with a middle dot between them when both are there.
pub fn music_byline(artist: &str, album: &str) -> String {
    let dot = if !artist.is_empty() && !album.is_empty() {
        "   \u{b7}   "
    } else {
        ""
    };
    format!("{artist}{dot}{album}")
}

/// `FormRow.head-text`: the label alone for an info row, else the label, a colon and what it shows (when it shows something).
pub fn form_head_text(kind: &str, label: &str, shown: &str) -> String {
    if kind == "info" || shown.is_empty() {
        label.to_string()
    } else {
        format!("{label}: {shown}")
    }
}

/// `Pair.line`: the key, the shown value on the next line, and for an inherited pair its note on a third.
pub fn pair_line(key: &str, shown: &str, inherited: bool, note: &str) -> String {
    let tail = if inherited {
        format!("\n{note}")
    } else {
        String::new()
    };
    format!("{key}\n{shown}{tail}")
}

/// `Profile.first-fact-line`: the label of the first fact and its text, two spaces apart; "" with no fact.
pub fn profile_fact_line(first: Option<(&str, &str)>) -> String {
    first
        .map(|(label, text)| format!("{label}  {text}"))
        .unwrap_or_default()
}

/// `Diagnostic.line`: the file (and `:line` when it has one) and a colon before the message; just the message with no file.
pub fn diagnostic_line(file: &str, line: i64, message: &str) -> String {
    if file.is_empty() {
        message.to_string()
    } else if line > 0 {
        format!("{file}:{line}: {message}")
    } else {
        format!("{file}: {message}")
    }
}

/// `Game.side-lines`, `GameDetail.side-lines`: the lines under a game's cover: how it is started (or its source), the play
/// time (each only when it has one) and, always, when it was last played.
pub fn game_side_lines(first: &str, playtime: &str, last: &str) -> String {
    let a = if first.is_empty() {
        String::new()
    } else {
        format!("{first}\n")
    };
    let b = if playtime.is_empty() {
        String::new()
    } else {
        format!("{playtime}\n")
    };
    format!("{a}{b}{last}")
}

/// `ArtItem.byline`: "by X", "W x H", the style and "in use" in one line, parted by middle dots. A part that follows nothing
/// still brings its dot: the line is built the way the theme built it.
pub fn art_byline(by: &str, width: i64, height: i64, style: &str, current: bool) -> String {
    let dot = "   \u{b7}   ";
    let dims = if width > 0 && height > 0 {
        format!("{width} x {height}")
    } else {
        String::new()
    };
    let mut s = if by.is_empty() {
        String::new()
    } else {
        format!("{} {by}", tr("by"))
    };
    if !by.is_empty() && !dims.is_empty() {
        s.push_str(dot);
    }
    s.push_str(&dims);
    if !style.is_empty() {
        s.push_str(dot);
        s.push_str(style);
    }
    if current {
        s.push_str(dot);
        s.push_str(&tr("in use"));
    }
    s
}
