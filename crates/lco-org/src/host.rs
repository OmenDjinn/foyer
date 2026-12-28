//! What the organizing brain asks of the host that runs it (the Hub of `lco-ui` now, the NXE
//! `Live` host next): where the user is, the plain list's sort, the world to query, and the
//! outputs (view models, events, toasts, text entries, confirmations, writes).
//!
//! The host owns the [`Org`]: the functions of this crate take `&mut dyn OrgHost` alone and reach
//! the state through [`OrgHost::org`], re-fetched after every host call, so the host may call back
//! into the brain (a `rebuild` fills the panel again) with no borrow held across it.

use crate::org::Org;
use crate::query::{RulesReq, ScopeReq, SharedState};
use lco_api::fill::{LibraryState, PresetsState};
use lco_base::ExtFieldSource;
use lco_rules::FilterState;
use std::path::PathBuf;
use std::sync::Arc;

/// Where the user is, as far as the organizing goes.
#[derive(Clone, Debug, Default)]
pub struct Place {
    pub route: String,
    pub params: String,
    /// the filter panel layer is open
    pub filter_open: bool,
    /// the smart playlist the view shows (a `pl:<id>` tab or collection), if it is one
    pub playlist_tab: Option<i64>,
}

/// What the view lists when it is not a playlist.
#[derive(Clone, Debug)]
pub struct ViewScope {
    pub scope: ScopeReq,
    /// the current tab is Recently played
    pub recent: bool,
}

/// The phase 3 list's own sort settings.
#[derive(Clone, Debug, Default)]
pub struct Plain {
    /// `cfg.library_sort`, as stored
    pub library_sort: String,
    /// the user's reversal of the mode's own direction (`sort_desc`)
    pub desc: bool,
    pub show_hidden: bool,
}

/// A change of the plain list's settings.
#[derive(Clone, Debug)]
pub enum PlainChange {
    /// `cfg.library_sort` and `sort_desc`; `save` also writes the config later
    Mode { key: String, desc: bool, save: bool },
    /// only `sort_desc`
    Desc(bool),
    /// the phase 3 `group_by` goes
    ClearGroup,
}

/// The world a request is made against.
#[derive(Clone)]
pub struct World {
    pub state: Option<SharedState>,
    pub state_path: Option<PathBuf>,
    pub pga_path: Option<PathBuf>,
    pub ext: Option<Arc<dyn ExtFieldSource>>,
    pub ident_gen: u64,
    pub now: i64,
    /// tests and snapshots: the engine answers on the calling thread
    pub inline: bool,
    /// the running and launching game keys, sorted
    pub running: Vec<String>,
    /// the key of the selected game
    pub selected: Option<String>,
}

/// What the Rules editor (E3-5e.4) adds to a request.
#[derive(Clone, Debug, Default)]
pub struct Extras {
    pub rules: Option<RulesReq>,
    pub values_of: Option<String>,
}

/// A text entry to open (it opens the `text-entry` layer too).
#[derive(Clone, Debug, Default)]
pub struct EntrySpec {
    pub owner: String,
    pub title: String,
    pub value: String,
    pub max_length: usize,
}

/// A question for the confirmation window.
#[derive(Clone, Debug)]
pub enum OrgAsk {
    PresetDelete {
        id: i64,
        name: String,
        title: String,
        body: String,
        allow: String,
    },
    /// a question of the Rules editor (the answer goes to [`crate::rules_ask_answered`])
    Rules {
        title: String,
        body: String,
        allow: String,
    },
}

/// The Undo a write offers (the host maps it to its own Undo type).
#[derive(Clone, Debug)]
pub enum OrgUndoSpec {
    PresetOverwrite {
        id: i64,
        old: FilterState,
    },
    PresetDelete(Box<lco_state::organize::PresetUndo>),
    /// a tag, status, field or playlist renamed: `kind` is `tags`, `statuses`, `fields`, `preset` or `playlists`
    Renamed {
        kind: String,
        id: i64,
        old: String,
    },
    TagCreate {
        id: i64,
    },
    StatusCreate {
        id: i64,
    },
    FieldCreate {
        id: i64,
    },
    /// A smart playlist made: the row's stamp too (the second it was made, `lco_base::now()`), because a row id can
    /// be handed out again after a delete. The name is not part of it: a rename must not stop the Undo.
    PlaylistCreate {
        id: i64,
        created_at: Option<i64>,
    },
}

/// A one-of list to pick from (the field, operator, value and sort pickers, a new field's type).
#[derive(Clone, Debug, Default)]
pub struct PickSpec {
    pub owner: String,
    pub title: String,
    /// `(id, label)`
    pub choices: Vec<(String, String)>,
    /// the id on now ("" = none)
    pub current: String,
}

/// The names the tab strip owns (a playlist may not take them, D19).
pub const TAB_NAMES: [&str; 3] = ["All", "Favourites", "Recent"];

/// What an Ok write hands the open Rules editor: the state it now has saved, and a name it keeps.
#[derive(Clone, Debug, Default)]
pub struct EditorAfter {
    /// `(rule text, sort, limit)` now stored (the editor is clean again, a damaged rule is replaced)
    pub saved: Option<(String, String, Option<i64>)>,
    /// `(playlist id, name)`: the editor open on that playlist shows this name
    pub name: Option<(i64, String)>,
    /// the row a new playlist got: an editor that had no row yet (`id` None) is now that playlist
    pub id: Option<i64>,
}

/// What a write job ended with (made on the writer thread, taken on the UI thread by [`crate::wrote`]).
pub struct OrgWrote {
    pub result: lco_state::Result<String>,
    /// what the open Rules editor takes over once (and only if) the write succeeded
    pub editor: Option<EditorAfter>,
    /// the preset the write made the active one
    pub set_preset: Option<(i64, FilterState)>,
    /// the preset the write removed (the active mark goes when it is that one)
    pub clear_preset: Option<i64>,
    pub undo: Option<(String, OrgUndoSpec)>,
}

/// The contract a host keeps (the Hub and the NXE `Live` both do):
/// - `rebuild` re-enters the brain: it calls [`crate::fill`] and the request path ([`crate::request`]),
///   as the Hub's rebuild does, so a changed filter reaches the engine and the panel.
/// - a host with no wake per answer polls [`crate::drain`]; one with a wake calls [`crate::drain_one`].
/// - `open_entry` also opens the text-entry layer.
/// - `ask(PresetDelete)` routes its confirmation into [`crate::delete_preset`].
/// - `write_state` sets the host's busy mark and toasts its own failure; `written` clears the mark.
pub trait OrgHost {
    /// The organizing state.
    fn org(&mut self) -> &mut Org;
    fn org_ref(&self) -> &Org;

    // ----- where the user is -----
    fn place(&self) -> Place;
    fn view_scope(&self) -> ViewScope;

    // ----- the plain list -----
    fn plain(&self) -> Plain;
    fn set_plain(&mut self, change: PlainChange);

    // ----- the world to query -----
    /// A state.db file, a pga.db and the connection: can the engine be asked?
    fn can_query(&self) -> bool;
    fn world(&self) -> World;
    /// What the `lco-query` thread calls after it queued an answer in the inbox: the host then
    /// calls [`crate::drain_one`] on its UI thread (the Hub's queue message), or polls [`crate::drain`].
    fn wake_fn(&self) -> Box<dyn Fn() + Send>;

    // ----- outputs -----
    fn library(&mut self) -> &mut LibraryState;
    fn library_ref(&self) -> &LibraryState;
    fn presets_state(&mut self) -> &mut PresetsState;
    /// Rebuild the view (the list, the panel, the filled state).
    fn rebuild(&mut self);
    /// The data the screen reads changed on an answer: the host reads its data again.
    fn refresh_due(&mut self);
    fn event(&mut self, text: String);
    /// A failed-looking toast of the short kind (a query that failed, once).
    fn failed_toast(&mut self, text: String);
    fn open_entry(&mut self, spec: EntrySpec);
    /// The owner and the text of the open text entry.
    fn entry(&self) -> (String, String);
    fn entry_error(&mut self, e: &str);
    fn ask(&mut self, ask: OrgAsk) -> bool;
    /// Run a write on the writer thread; its answer comes back to [`crate::wrote`].
    fn write(&mut self, job: Box<dyn FnOnce() -> OrgWrote + Send>);
    /// The connection for an organizer write (and the `busy` mark set), or the toast that says why
    /// there is none.
    fn write_state(&mut self) -> Option<SharedState>;
    /// A write ended: the toast (with its Undo), the data read again.
    fn written(&mut self, r: lco_state::Result<String>, undo: Option<(String, OrgUndoSpec)>);
    fn save_later(&mut self);
    /// The filter left the Library family (a toast with Undo, in the host).
    fn left_family(&mut self);
    /// The Rules editor's part of a request.
    fn extras(&self) -> Extras;
    /// An engine answer carried values: refill the open value picker.
    fn values_arrived(&mut self);
    /// The text entry of an owner that is not the brain's changed.
    fn manage_entry_edited(&mut self);
    /// Open a one-of list ([`PickSpec`]); its answer comes back to [`crate::picked`]. False: this host has
    /// no such list (the step does not run).
    fn pick(&mut self, _spec: PickSpec) -> bool {
        false
    }
    /// Close the list [`OrgHost::pick`] opened.
    fn close_pick(&mut self) {}
    /// The Rules editor ended (Back with nothing to guard): the host leaves its page.
    fn rules_left(&mut self) {}
}
