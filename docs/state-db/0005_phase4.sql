-- docs/state-db/0005_phase4.sql
-- Phase 4: library core, Properties, user categories, organizing. Additive. Applied AFTER
-- 0004_hardening.sql (hardening round 1, merged), which owns: the rebuilt per-game tables, the `play` view
-- (NULL = unknown, 'lutris' baseline source in play_external), game_identity.detail and
-- game_identity.cats_stale, and the indexes game_state_completion and custom_field_val_field.
-- This file must not create or drop any of those. 0002 and 0004 are not edited.
-- Applied by the existing runner in one transaction, after a copy to state.db.bak-v4. Two things a
-- plain SQL file cannot do (Unicode folding) are done by the Rust step `migrate_0005_names`, which
-- the runner calls inside the same transaction right after this file: see the end of this file. The runner
-- must run PRAGMA foreign_key_check at the end and fail the migration on any row (revision 3: the tag rebuild).
-- Phase 4 M0 check (the lead): this file, run in one transaction with foreign_keys ON on a database built by the real
-- runner from 0001 to 0004 (empty, and filled: identities, tags, game_tag, statuses, custom fields, sessions, playlists,
-- badges), applies, leaves PRAGMA foreign_key_check and integrity_check clean and keeps every old row; tag and console_category
-- ids are not reused after a delete; the nine epoch triggers bump their counters. The file is final for M1: the data agent
-- writes the runner step and the Rust fold step; a change of this file goes through the lead (docs/phase4/record.md).

-- 1. The console's registry of categories. Lutris deletes a category with no games on every
--    sidebar refresh (L/gui/widgets/sidebar.py:746, L/database/categories.py:232-257), so an
--    empty one can only live here until its first game is added. lutris_id NULL = not in pga.db.
--    origin: 'console' = made in this app, 'lutris' = found in pga.db. Both are pinned (tab strip) when the row
--    is created; the user can switch a tab off in the collection menu (collection.pin) and reconcile never
--    re-pins (spec D80).
--    Rules refer to a category by this row's id (stable), never by name (5.1).
CREATE TABLE console_category (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,  -- never reused after a delete: rules store this id (D46, D78)
    name         TEXT    NOT NULL,                 -- as shown: trimmed, single spaces, NFC
    lutris_name  TEXT,                             -- the EXACT categories.name bytes in pga.db (may be NFD); NULL = not in pga.db. Preconditions use id AND this, never `name`
    name_fold    TEXT    NOT NULL,                 -- fold(name): the duplicate check (lco_base::fold); unique through the index below, which the fold re-run can drop and recreate
    lutris_id    INTEGER,                          -- categories.id in pga.db
    origin       TEXT    NOT NULL DEFAULT 'console' CHECK (origin IN ('console', 'lutris')),
    color_token  TEXT    NOT NULL DEFAULT '',      -- room for later; no UI in phase 4
    icon         TEXT    NOT NULL DEFAULT '',      -- room for later
    position     INTEGER NOT NULL DEFAULT 0,       -- room for later
    pinned       INTEGER NOT NULL DEFAULT 1 CHECK (pinned IN (0, 1)),
    last_count   INTEGER NOT NULL DEFAULT 0,
    member_keys  TEXT    NOT NULL DEFAULT '',      -- the member game_keys at the last load, one per line (4.5: Jaccard overlap tells a rename from id reuse)
    gone_loads   INTEGER NOT NULL DEFAULT 0,       -- consecutive loads in which the pga row was missing
    gone_since   INTEGER,                          -- unix seconds of the first such load
    attention    TEXT    NOT NULL DEFAULT '',      -- '' or: 'twin-name', 'gone-in-lutris' (never on the tab strip), 'maybe-renamed', 'deleted' (the 10 s Undo window; gone_since = delete time)
    created_at   INTEGER NOT NULL
);
CREATE UNIQUE INDEX console_category_fold ON console_category (name_fold);
CREATE INDEX console_category_lutris ON console_category (lutris_id);

-- 2. Playlists (smart only in phase 4): tab pinning and creation time. A playlist made in the
--    app is pinned by the code that creates it; the column default is 0.
ALTER TABLE playlist ADD COLUMN pinned     INTEGER NOT NULL DEFAULT 0 CHECK (pinned IN (0, 1));
ALTER TABLE playlist ADD COLUMN created_at INTEGER;

-- 3. Presets.
ALTER TABLE filter_preset ADD COLUMN created_at INTEGER;

-- 4. Names: one fold function for tags and statuses too (D19, D44). `name_fold` is filled and made
--    UNIQUE by the Rust step below (SQLite cannot fold Unicode). No default is a valid fold, so the
--    column is nullable until the step has run.
--    4a. tag is rebuilt with AUTOINCREMENT so a deleted id is never reused (rules store tag ids, D46, D78).
--        SQLite cannot add AUTOINCREMENT to a table. game_tag is saved first and refilled: DROP TABLE tag
--        with foreign_keys = ON would cascade-delete its rows. The old UNIQUE COLLATE NOCASE on `name` is
--        dropped: the Rust step creates tag_name_fold UNIQUE, which is stricter (NOCASE-equal text is
--        fold-equal). The sequence starts at the highest id in use, so ids deleted before this migration
--        cannot be told apart; from here on none is reused.
CREATE TEMP TABLE game_tag_save AS SELECT game_key, tag_id FROM game_tag;
CREATE TABLE tag_new (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    name        TEXT NOT NULL,
    color_token TEXT NOT NULL DEFAULT '',
    name_fold   TEXT                      -- filled and made UNIQUE by migrate_0005_names
);
INSERT INTO tag_new (id, name, color_token) SELECT id, name, color_token FROM tag;
DROP TABLE game_tag;
DROP TABLE tag;
ALTER TABLE tag_new RENAME TO tag;
CREATE TABLE game_tag (                   -- the definition of 0004_hardening
    game_key TEXT    NOT NULL REFERENCES game_identity (game_key) ON DELETE CASCADE,
    tag_id   INTEGER NOT NULL REFERENCES tag (id) ON DELETE CASCADE,
    PRIMARY KEY (game_key, tag_id)
);
INSERT INTO game_tag SELECT game_key, tag_id FROM game_tag_save;
CREATE INDEX game_tag_tag ON game_tag (tag_id);
DROP TABLE game_tag_save;
--    4b. the status names
ALTER TABLE completion_status ADD COLUMN name_fold TEXT;

-- 5. Badges: what the theme needs to choose among few slots (api 1.2 Badge fields), and the
--    seeds' values (section 5.8 gives each core badge its rule or source line).
ALTER TABLE badge_def ADD COLUMN kind        TEXT    NOT NULL DEFAULT 'flag';
ALTER TABLE badge_def ADD COLUMN tone        TEXT    NOT NULL DEFAULT 'neutral';
ALTER TABLE badge_def ADD COLUMN importance  INTEGER NOT NULL DEFAULT 50;
ALTER TABLE badge_def ADD COLUMN scope       TEXT    NOT NULL DEFAULT 'both' CHECK (scope IN ('tile', 'page', 'both'));
ALTER TABLE badge_def ADD COLUMN enabled     INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1));
ALTER TABLE badge_def ADD COLUMN description TEXT    NOT NULL DEFAULT '';
UPDATE badge_def SET tone = 'good',    importance = 90, scope = 'both', kind = 'state'
    WHERE key = 'running';
UPDATE badge_def SET tone = 'accent',  importance = 70, scope = 'both', kind = 'flag'
    WHERE key = 'favourite';
UPDATE badge_def SET tone = 'neutral', importance = 40, scope = 'page', kind = 'flag'
    WHERE key = 'installed';
UPDATE badge_def SET tone = 'neutral', importance = 20, scope = 'page', kind = 'flag'
    WHERE key = 'hidden';
UPDATE badge_def SET tone = 'accent',  importance = 30, scope = 'page', kind = 'flag', label = 'Recently installed'
    WHERE key = 'new';
UPDATE badge_def SET tone = 'good',    importance = 50, scope = 'page', kind = 'status'
    WHERE key = 'completed';
UPDATE badge_def SET tone = 'neutral', importance = 10, scope = 'page', kind = 'progress'
    WHERE key = 'achievements';

-- 6. What Properties changed in Lutris: "Restore previous" list and support. `changes` holds old and
--    new text with secret-looking values masked for EVERY key (4.4 step 9, D40); `game_key` ties
--    the row, and the backup folder, to the game's identity, not to the config file name.
CREATE TABLE properties_edit (
    id             INTEGER PRIMARY KEY,
    game_key       TEXT    NOT NULL REFERENCES game_identity (game_key) ON DELETE CASCADE,
    configpath     TEXT    NOT NULL,                -- the config name at the time of the edit
    at             INTEGER NOT NULL,
    helper_version TEXT    NOT NULL,
    lutris_version TEXT    NOT NULL,
    backup_path    TEXT    NOT NULL,                -- the copy taken before the write
    changes        TEXT    NOT NULL,                -- JSON {"game":{"args":["old","new"]}}, masked
    result         TEXT    NOT NULL CHECK (result IN ('ok', 'refused', 'conflict', 'verify-failed', 'restored', 'overwritten', 'recovered', 'interrupted'))
);
CREATE INDEX properties_edit_game ON properties_edit (game_key, at);

-- 7. Index the rule compiler relies on. game_state_completion and custom_field_val_field already
--    exist (0004_hardening) and are NOT created here.
CREATE INDEX IF NOT EXISTS custom_field_multi_field ON custom_field_multi (field_id, value);

-- 8. Epochs (spec 4.2 item 7, D71). The play epoch and the field epoch are rows that triggers bump in the
--    same transaction as the change, so a new writer cannot forget to invalidate t_play / t_field_best.
--    (The state epoch is PRAGMA data_version, read by the query connection; it needs no table.)
--    set_lutris_baseline must write only rows whose values changed: an UPDATE that sets the same values
--    still fires the trigger and would rebuild t_play after every library read.
CREATE TABLE epoch (name TEXT PRIMARY KEY, n INTEGER NOT NULL) WITHOUT ROWID;
INSERT INTO epoch (name, n) VALUES ('play', 0), ('field', 0);
CREATE TRIGGER play_session_epoch_i  AFTER INSERT ON play_session  BEGIN UPDATE epoch SET n = n + 1 WHERE name = 'play';  END;
CREATE TRIGGER play_session_epoch_u  AFTER UPDATE ON play_session  BEGIN UPDATE epoch SET n = n + 1 WHERE name = 'play';  END;
CREATE TRIGGER play_session_epoch_d  AFTER DELETE ON play_session  BEGIN UPDATE epoch SET n = n + 1 WHERE name = 'play';  END;
CREATE TRIGGER play_external_epoch_i AFTER INSERT ON play_external BEGIN UPDATE epoch SET n = n + 1 WHERE name = 'play';  END;
CREATE TRIGGER play_external_epoch_u AFTER UPDATE ON play_external BEGIN UPDATE epoch SET n = n + 1 WHERE name = 'play';  END;
CREATE TRIGGER play_external_epoch_d AFTER DELETE ON play_external BEGIN UPDATE epoch SET n = n + 1 WHERE name = 'play';  END;
CREATE TRIGGER field_value_epoch_i   AFTER INSERT ON field_value   BEGIN UPDATE epoch SET n = n + 1 WHERE name = 'field'; END;
CREATE TRIGGER field_value_epoch_u   AFTER UPDATE ON field_value   BEGIN UPDATE epoch SET n = n + 1 WHERE name = 'field'; END;
CREATE TRIGGER field_value_epoch_d   AFTER DELETE ON field_value   BEGIN UPDATE epoch SET n = n + 1 WHERE name = 'field'; END;

INSERT INTO schema_version (version, name, applied_at) VALUES (5, 'phase4', strftime('%s', 'now'));

-- Rust step `migrate_0005_names` (runs in the same transaction, after the statements above):
--   a. fill tag.name_fold and completion_status.name_fold with fold(trim, collapse spaces, NFC);
--   b. where two rows now share a fold (the fold does not remove accents: 'Café' and 'CAFÉ' (and an NFD
--      'Café') are one fold, 'cafe' is another), merge them: the lowest id stays, game_tag rows move to it
--      (INSERT OR IGNORE, then delete the others), games using the removed statuses move to the
--      kept one; the merge count goes to kv 'migrate.0005.merged' and one toast;
--      (revision 3, fix 2; RL-4) in the SAME transaction every stored rule JSON (filter_preset.rules,
--      playlist.rules, badge_def.rule) is rewritten from each removed tag id (and removed status key)
--      to the kept one, as the category merge of D41 does, so nothing goes `missing` (test migrate_merge_rewrites_rules);
--   c. CREATE UNIQUE INDEX tag_name_fold ON tag (name_fold); the same for completion_status (create_tag then
--      tests uniqueness by name_fold, not by the dropped NOCASE unique);
--   d. store kv 'fold.version' (the version of the pinned fold crate, lco_base) so a later change of the
--      crate re-runs a separate post-step at start (no schema change needed). That re-run does NOT repeat
--      step c as written (a second CREATE UNIQUE INDEX fails, and step a under a live unique index can hit a
--      constraint): it drops tag_name_fold, the completion_status index and console_category_fold, recomputes
--      EVERY name_fold (tag, completion_status, console_category), merges twins (console_category twins get
--      the Lutris-id suffix and attention 'twin-name', never merged; a console-only twin with lutris_id NULL gets
--      ' (<registry id>)'; tag and status merges rewrite the stored rules as in step b, and a rule JSON that does
--      not parse is left byte-identical), recreates the indexes with
--      IF NOT EXISTS, stores the version and runs PRAGMA foreign_key_check (spec 4.2, revision 3 fix 1). Before it
--      starts, state.db is copied to state.db.bak-fold-<old>-<new>; a failure rolls it back and does not stop the
--      start (spec 4.2, revision 4). Only the holder of app.lock runs this and every other migration (spec 4.6).
--   The runner needs a post-step hook for this (MIGRATIONS entries get an optional fn run in the same
--   transaction, then PRAGMA foreign_key_check; LATEST = 5): spec 4.2.
