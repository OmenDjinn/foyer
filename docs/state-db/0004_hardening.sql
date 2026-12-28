-- state.db migration 0004 (phase 3 hardening). Every timestamp in this database is unix seconds
-- UTC (INTEGER); durations are seconds.
--
-- * Foreign keys of the per-game tables: ON DELETE CASCADE for children of game_identity,
--   ON DELETE SET NULL for game_state.completion_id (deleting a custom status no longer fails
--   while games use it), CHECKs for ratings and flags. SQLite cannot alter a foreign key, so
--   each table is rebuilt (create new, copy, drop, rename).
-- * `play` returns NULL (unknown) when no source knows a number, never 0. 'lutris' is a
--   play_external source: a baseline from the games table for games no store reports.
-- * game_identity.detail: the tie-break witness (the Lutris config name). The fingerprint is
--   now the stable service/slug+runner part. game_identity.cats_stale: 1 when the identity was
--   re-minted for a reused Lutris id and Lutris category rows of that id may still belong to
--   the previous game.
-- * Lookup indexes for the 5000-game case.

DROP VIEW play;

ALTER TABLE game_identity ADD COLUMN detail TEXT NOT NULL DEFAULT '';
ALTER TABLE game_identity ADD COLUMN cats_stale INTEGER NOT NULL DEFAULT 0 CHECK (cats_stale IN (0, 1));

-- game_state
CREATE TABLE game_state_new (
    game_key        TEXT PRIMARY KEY REFERENCES game_identity (game_key) ON DELETE CASCADE,
    completion_id   INTEGER REFERENCES completion_status (id) ON DELETE SET NULL,
    user_rating     REAL CHECK (user_rating IS NULL OR (user_rating >= 0 AND user_rating <= 10)),
    notes           TEXT NOT NULL DEFAULT '',
    added_at        INTEGER,
    last_attract_at INTEGER
);
INSERT INTO game_state_new SELECT game_key, completion_id,
    CASE WHEN user_rating IS NULL THEN NULL ELSE MIN(10, MAX(0, user_rating)) END,
    notes, added_at, last_attract_at FROM game_state;
DROP TABLE game_state;
ALTER TABLE game_state_new RENAME TO game_state;
CREATE INDEX game_state_completion ON game_state (completion_id);

-- game_tag
CREATE TABLE game_tag_new (
    game_key TEXT    NOT NULL REFERENCES game_identity (game_key) ON DELETE CASCADE,
    tag_id   INTEGER NOT NULL REFERENCES tag (id) ON DELETE CASCADE,
    PRIMARY KEY (game_key, tag_id)
);
INSERT INTO game_tag_new SELECT game_key, tag_id FROM game_tag;
DROP TABLE game_tag;
ALTER TABLE game_tag_new RENAME TO game_tag;
CREATE INDEX game_tag_tag ON game_tag (tag_id);

-- custom_field_val / custom_field_multi
CREATE TABLE custom_field_val_new (
    game_key TEXT    NOT NULL REFERENCES game_identity (game_key) ON DELETE CASCADE,
    field_id INTEGER NOT NULL REFERENCES custom_field_def (id) ON DELETE CASCADE,
    v_text   TEXT,
    v_num    REAL,
    PRIMARY KEY (game_key, field_id)
);
INSERT INTO custom_field_val_new SELECT game_key, field_id, v_text, v_num FROM custom_field_val;
DROP TABLE custom_field_val;
ALTER TABLE custom_field_val_new RENAME TO custom_field_val;
CREATE INDEX custom_field_val_field ON custom_field_val (field_id, v_num);

CREATE TABLE custom_field_multi_new (
    game_key TEXT    NOT NULL REFERENCES game_identity (game_key) ON DELETE CASCADE,
    field_id INTEGER NOT NULL REFERENCES custom_field_def (id) ON DELETE CASCADE,
    value    TEXT    NOT NULL,
    PRIMARY KEY (game_key, field_id, value)
);
INSERT INTO custom_field_multi_new SELECT game_key, field_id, value FROM custom_field_multi;
DROP TABLE custom_field_multi;
ALTER TABLE custom_field_multi_new RENAME TO custom_field_multi;

-- field_value
CREATE TABLE field_value_new (
    game_key   TEXT    NOT NULL REFERENCES game_identity (game_key) ON DELETE CASCADE,
    field      TEXT    NOT NULL,
    source     TEXT    NOT NULL,
    v_text     TEXT,
    v_num      REAL,
    display    TEXT,
    override   INTEGER NOT NULL DEFAULT 0 CHECK (override IN (0, 1)),
    fetched_at INTEGER NOT NULL,
    as_of      INTEGER,
    confidence REAL,
    PRIMARY KEY (game_key, field, source)
);
INSERT INTO field_value_new SELECT game_key, field, source, v_text, v_num, display,
    CASE WHEN override <> 0 THEN 1 ELSE 0 END, fetched_at, as_of, confidence FROM field_value;
DROP TABLE field_value;
ALTER TABLE field_value_new RENAME TO field_value;
CREATE INDEX field_value_num ON field_value (field, v_num);

-- play_session / play_external
CREATE TABLE play_session_new (
    id             INTEGER PRIMARY KEY,
    game_key       TEXT    NOT NULL REFERENCES game_identity (game_key) ON DELETE CASCADE,
    started        INTEGER NOT NULL,
    ended          INTEGER,
    seconds_active INTEGER NOT NULL DEFAULT 0 CHECK (seconds_active >= 0),
    seconds_paused INTEGER NOT NULL DEFAULT 0 CHECK (seconds_paused >= 0),
    heartbeat      INTEGER,
    source         TEXT    NOT NULL DEFAULT 'console'
);
INSERT INTO play_session_new SELECT id, game_key, started, ended, MAX(0, seconds_active),
    MAX(0, seconds_paused), heartbeat, source FROM play_session;
DROP TABLE play_session;
ALTER TABLE play_session_new RENAME TO play_session;
CREATE INDEX play_session_game ON play_session (game_key, started);

CREATE TABLE play_external_new (
    game_key      TEXT PRIMARY KEY REFERENCES game_identity (game_key) ON DELETE CASCADE,
    total_seconds INTEGER NOT NULL CHECK (total_seconds >= 0),
    last_played   INTEGER,
    source        TEXT NOT NULL,            -- 'steam-local', an extension id, or 'lutris' (baseline)
    fetched_at    INTEGER NOT NULL
);
INSERT INTO play_external_new SELECT game_key, MAX(0, total_seconds), last_played, source, fetched_at
    FROM play_external;
DROP TABLE play_external;
ALTER TABLE play_external_new RENAME TO play_external;

-- achievement_summary
CREATE TABLE achievement_summary_new (
    game_key       TEXT PRIMARY KEY REFERENCES game_identity (game_key) ON DELETE CASCADE,
    unlocked       INTEGER NOT NULL CHECK (unlocked >= 0),
    total          INTEGER NOT NULL CHECK (total >= 0),
    last_unlock_at INTEGER,
    source         TEXT NOT NULL,
    fetched_at     INTEGER NOT NULL
);
INSERT INTO achievement_summary_new SELECT game_key, MAX(0, unlocked), MAX(0, total), last_unlock_at,
    source, fetched_at FROM achievement_summary;
DROP TABLE achievement_summary;
ALTER TABLE achievement_summary_new RENAME TO achievement_summary;

-- playlist_item
CREATE TABLE playlist_item_new (
    playlist_id INTEGER NOT NULL REFERENCES playlist (id) ON DELETE CASCADE,
    game_key    TEXT    NOT NULL REFERENCES game_identity (game_key) ON DELETE CASCADE,
    pos         INTEGER NOT NULL,
    PRIMARY KEY (playlist_id, game_key)
);
INSERT INTO playlist_item_new SELECT playlist_id, game_key, pos FROM playlist_item;
DROP TABLE playlist_item;
ALTER TABLE playlist_item_new RENAME TO playlist_item;
CREATE INDEX playlist_item_game ON playlist_item (game_key);

-- library_record keeps its row when an identity goes away (the record is the offline copy).
CREATE INDEX library_record_game ON library_record (game_key);
CREATE INDEX ext_event_queue_created ON ext_event_queue (created_at);
CREATE INDEX game_identity_state ON game_identity (source, state);

-- play.* in rules and shelves: external playtime when a store (or the 'lutris' baseline)
-- reports it, else the console's own sessions. NULL means unknown, never 0.
CREATE VIEW play AS
SELECT i.game_key AS game_key,
       COALESCE(e.total_seconds, s.total)                 AS total_seconds,
       COALESCE(e.last_played, s.last)                    AS last_played,
       COALESCE(s.n, 0)                                   AS sessions,
       s.first                                            AS first_played,
       CASE WHEN e.game_key IS NOT NULL THEN e.source
            WHEN s.n IS NOT NULL THEN 'console' ELSE NULL END AS source
FROM game_identity i
LEFT JOIN play_external e ON e.game_key = i.game_key
LEFT JOIN (SELECT game_key, SUM(seconds_active) AS total, MAX(COALESCE(ended, started)) AS last,
                  COUNT(*) AS n, MIN(started) AS first
           FROM play_session GROUP BY game_key) s ON s.game_key = i.game_key;

INSERT INTO schema_version (version, name, applied_at) VALUES (4, 'hardening', strftime('%s', 'now'));
