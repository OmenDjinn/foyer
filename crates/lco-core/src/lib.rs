//! lco-core: everything lutris-console knows about Lutris. No UI code.
//!
//! Modules: [`paths`], [`library`], [`media`], [`launch`], [`tracker`], [`stop`],
//! [`config`], [`guide`], [`guide_chord`], [`categories`], [`policy`], [`lutris_helper`], [`lutris_probe`], [`mask`],
//! [`own_memory`], [`steam_bridge`], [`steam_env`], [`steam_hidden`], [`steam_login`], [`steam_reclaim`], [`steam_start`], [`steam_starts`], [`lutris_env`], [`yaml_watch`], [`self_exe`]. See `docs/api.md` in the repository for the overview.
//!
//! Hard rules for this crate:
//! * Lutris data is read only, with ONE exception: [`categories`] writes `pga.db` (the `favorite` and
//!   `.hidden` flags since phase 2; the user's categories since phase 4: create, add, remove, rename,
//!   merge, delete and its Undo; a game that is installed in Steam and missing in Lutris, for [`steam_hidden`]),
//!   each in one short IMMEDIATE transaction, a dated backup before the
//!   first write of a process and a fresh snapshot before every destructive one. Every write takes the
//!   [`policy::WritePolicy`] (spec 4.9). Everything else opens `pga.db` `SQLITE_OPEN_READ_ONLY`.
//! * Nothing here ever creates a Lutris directory, above all not `~/.config/lutris`
//!   (its existence silently switches Lutris to an empty config).
//! * Nothing signals a process except members of a game group found by the tracker (for a Steam
//!   game: the subtree of its `reaper SteamLaunch AppId=N`, never Steam itself), and only after
//!   re-checking the process start time. Never `killpg`, never `cgroup.kill`.
#![warn(missing_docs)]

pub mod app_icons;
pub mod apps;
pub mod arrange;
pub mod avatar_page;
pub mod avatar_unlocks;
pub mod avatar_wear;
pub mod browser;
pub mod captures;
pub mod categories;
pub mod config;
pub mod cover_colours;
pub mod downloads;
pub mod form_level;
pub mod form_order;
pub mod frames_page;
pub mod friend_notes;
pub mod friends;
pub mod game_halt;
pub mod game_volume;
pub mod guide;
pub mod guide_cards;
pub mod guide_chord;
pub mod guide_menu;
pub mod guide_params;
pub mod guide_pictures;
pub mod guide_sound;
pub mod hot;
pub mod launch;
pub mod library;
pub mod library_sync;
pub mod limited;
pub mod logo_draft;
pub mod logo_places;
pub mod lutris_env;
pub mod lutris_helper;
pub mod lutris_probe;
pub mod own_lutris;
pub mod mangohud;
pub mod mask;
pub mod media;
pub mod memory_log;
pub mod nexus;
pub mod notices;
pub mod osk;
pub mod own_memory;
pub mod pad_combo;
pub mod params_preview;
pub mod paths;
pub mod policy;
pub mod preview;
mod procinfo;
pub mod profile_page;
pub mod programs;
pub mod search;
pub mod self_exe;
pub mod share;
pub mod share_tab;
pub mod side_panel;
pub mod sign;
pub mod social;
pub mod sort;
pub mod steam_bridge;
pub mod steam_env;
pub mod steam_hidden;
pub mod steam_library;
pub mod steam_login;
pub mod steam_names;
pub mod steam_reclaim;
pub mod steam_shortcuts;
pub mod steam_start;
pub mod steam_starts;
pub mod stop;
pub mod tracker;
pub mod trash;
pub mod trim;
pub mod ui_words;
pub mod wide_slots;
pub mod yaml_watch;

/// Error type shared by the fallible functions of this crate.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// A file could not be read.
    #[error("{path}: {source}")]
    Io {
        /// File or directory involved.
        path: std::path::PathBuf,
        /// Underlying error.
        #[source]
        source: std::io::Error,
    },
    /// The SQLite database could not be opened or queried.
    #[error("database {path}: {source}")]
    Db {
        /// Database path.
        path: std::path::PathBuf,
        /// Underlying error.
        #[source]
        source: rusqlite::Error,
    },
    /// A JSON or TOML file did not parse.
    #[error("{what}: {message}")]
    Parse {
        /// Which file or document.
        what: String,
        /// Parser message.
        message: String,
    },
    /// The lutris executable could not be found or started.
    #[error("lutris: {0}")]
    Launch(String),
    /// A write was not made because the [`policy::WritePolicy`] does not allow it (spec 4.9). The UI logs
    /// "not written" and goes on as if it had worked (the demo and test worlds).
    #[error("not written: {0}")]
    NotWritten(String),
    /// A category write was refused before it changed anything (spec 4.3): see
    /// [`categories::Refusal`]. Nothing was written, except for `clear_game_categories`, whose
    /// `Refused(Changed)` comes after its commit when a cleared link is back.
    #[error("{0}")]
    Refused(categories::Refusal),
    /// The backup or snapshot a write needs failed, so the write was not made (D47).
    #[error("Backup failed, nothing changed: {0}")]
    Backup(Box<Error>),
    /// Anything else.
    #[error("{0}")]
    Other(String),
}

/// Result alias used across lco-core.
pub type Result<T, E = Error> = std::result::Result<T, E>;
