-- state.db migration 0002: the console's own per-game state (phase 4 builds the screens, the
-- tables ship now so extensions and the metadata service can rely on them). Lutris stays the
-- source of truth for games, installed, runner, favourite and hidden (its own categories).

CREATE TABLE completion_status (
    id           INTEGER PRIMARY KEY,
    key          TEXT NOT NULL UNIQUE,
    label        TEXT NOT NULL,
    color_token  TEXT NOT NULL DEFAULT '',
    sort         INTEGER NOT NULL DEFAULT 0,
    is_completed INTEGER NOT NULL DEFAULT 0,
    builtin      INTEGER NOT NULL DEFAULT 0
);
INSERT INTO completion_status (key, label, sort, is_completed, builtin) VALUES
    ('not-played', 'Not played', 10, 0, 1), ('playing', 'Playing', 20, 0, 1),
    ('beaten', 'Beaten', 30, 1, 1), ('completed', 'Completed', 40, 1, 1),
    ('abandoned', 'Abandoned', 50, 0, 1), ('on-hold', 'On hold', 60, 0, 1),
    ('plan-to-play', 'Plan to play', 70, 0, 1);

CREATE TABLE game_state (
    game_key        TEXT PRIMARY KEY REFERENCES game_identity (game_key),
    completion_id   INTEGER REFERENCES completion_status (id),
    user_rating     REAL,                    -- 0..10, NULL = not rated
    notes           TEXT NOT NULL DEFAULT '',
    added_at        INTEGER,
    last_attract_at INTEGER
);

CREATE TABLE tag (
    id          INTEGER PRIMARY KEY,
    name        TEXT NOT NULL UNIQUE COLLATE NOCASE,
    color_token TEXT NOT NULL DEFAULT ''
);
CREATE TABLE game_tag (
    game_key TEXT    NOT NULL REFERENCES game_identity (game_key),
    tag_id   INTEGER NOT NULL REFERENCES tag (id) ON DELETE CASCADE,
    PRIMARY KEY (game_key, tag_id)
);
CREATE INDEX game_tag_tag ON game_tag (tag_id);

CREATE TABLE custom_field_def (
    id             INTEGER PRIMARY KEY,
    key            TEXT NOT NULL UNIQUE,
    label          TEXT NOT NULL,
    type           TEXT NOT NULL CHECK (type IN ('text','number','bool','date','enum','multi_enum','rating','duration')),
    options        TEXT NOT NULL DEFAULT '[]',   -- JSON, for enum types
    show_in_filters INTEGER NOT NULL DEFAULT 0,
    sort           INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE custom_field_val (
    game_key TEXT    NOT NULL REFERENCES game_identity (game_key),
    field_id INTEGER NOT NULL REFERENCES custom_field_def (id) ON DELETE CASCADE,
    v_text   TEXT,
    v_num    REAL,
    PRIMARY KEY (game_key, field_id)
);
CREATE TABLE custom_field_multi (
    game_key TEXT    NOT NULL REFERENCES game_identity (game_key),
    field_id INTEGER NOT NULL REFERENCES custom_field_def (id) ON DELETE CASCADE,
    value    TEXT    NOT NULL,
    PRIMARY KEY (game_key, field_id, value)
);

-- The merged metadata the metadata service writes (phase 5); user overrides win.
-- One row per (game, field, source). The reader picks the override row, else the best source
-- by priority. Numeric values keep v_num so filters and sorting stay in SQL.
CREATE TABLE field_value (
    game_key   TEXT    NOT NULL REFERENCES game_identity (game_key),
    field      TEXT    NOT NULL,            -- core id or x.<extension-id>.<name>
    source     TEXT    NOT NULL,            -- extension id, 'lutris', 'steam-local', 'user'
    v_text     TEXT,
    v_num      REAL,
    display    TEXT,                        -- pre-formatted text, locale independent form kept in v_*
    override   INTEGER NOT NULL DEFAULT 0,
    fetched_at INTEGER NOT NULL,
    as_of      INTEGER,                     -- when the source says the value was true
    confidence REAL,
    PRIMARY KEY (game_key, field, source)
);
CREATE INDEX field_value_num ON field_value (field, v_num);

-- Sessions measured by the console (phase 10 fills them; the table ships now).
CREATE TABLE play_session (
    id             INTEGER PRIMARY KEY,
    game_key       TEXT    NOT NULL REFERENCES game_identity (game_key),
    started        INTEGER NOT NULL,
    ended          INTEGER,                 -- NULL while running or after a crash (closed at last heartbeat)
    seconds_active INTEGER NOT NULL DEFAULT 0,
    seconds_paused INTEGER NOT NULL DEFAULT 0,
    heartbeat      INTEGER,
    source         TEXT    NOT NULL DEFAULT 'console'
);
CREATE INDEX play_session_game ON play_session (game_key, started);

-- Playtime reported by a store (Steam localconfig...). One visible source per game.
CREATE TABLE play_external (
    game_key      TEXT PRIMARY KEY REFERENCES game_identity (game_key),
    total_seconds INTEGER NOT NULL,
    last_played   INTEGER,
    source        TEXT NOT NULL,
    fetched_at    INTEGER NOT NULL
);

-- play.* in rules and shelves: external playtime when a store reports it, else our sessions.
-- (Replaced by migration 0004: total_seconds is NULL, not 0, when nothing is known.)
CREATE VIEW play AS
SELECT i.game_key AS game_key,
       COALESCE(e.total_seconds, s.total, 0)              AS total_seconds,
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

CREATE TABLE achievement_summary (
    game_key       TEXT PRIMARY KEY REFERENCES game_identity (game_key),
    unlocked       INTEGER NOT NULL,
    total          INTEGER NOT NULL,
    last_unlock_at INTEGER,
    source         TEXT NOT NULL,
    fetched_at     INTEGER NOT NULL
);

CREATE TABLE filter_preset (
    id       INTEGER PRIMARY KEY,
    name     TEXT NOT NULL,
    rules    TEXT NOT NULL,                 -- JSON rule tree (docs/phase3-spec.md section 7.4)
    group_by TEXT,
    sort     TEXT NOT NULL DEFAULT '{}',
    quick    INTEGER NOT NULL DEFAULT 0,
    position INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE playlist (
    id             INTEGER PRIMARY KEY,
    name           TEXT NOT NULL,
    kind           TEXT NOT NULL CHECK (kind IN ('manual', 'smart')),
    rules          TEXT NOT NULL DEFAULT '{}',
    sort           TEXT NOT NULL DEFAULT '{}',
    limit_n        INTEGER,
    hide_from_main INTEGER NOT NULL DEFAULT 0,
    builtin        INTEGER NOT NULL DEFAULT 0,
    icon           TEXT NOT NULL DEFAULT '',
    position       INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE playlist_item (
    playlist_id INTEGER NOT NULL REFERENCES playlist (id) ON DELETE CASCADE,
    game_key    TEXT    NOT NULL REFERENCES game_identity (game_key),
    pos         INTEGER NOT NULL,
    PRIMARY KEY (playlist_id, game_key)
);

CREATE TABLE badge_def (
    id      INTEGER PRIMARY KEY,
    key     TEXT NOT NULL UNIQUE,
    label   TEXT NOT NULL,
    icon    TEXT NOT NULL DEFAULT '',
    rule    TEXT,                           -- JSON rule, NULL for badges set by code
    source  TEXT NOT NULL DEFAULT 'core',   -- 'core' | 'user' | extension id
    builtin INTEGER NOT NULL DEFAULT 0
);
INSERT INTO badge_def (key, label, builtin) VALUES
    ('installed', 'Installed', 1), ('favourite', 'Favourite', 1), ('hidden', 'Hidden', 1),
    ('running', 'Running', 1), ('new', 'New', 1), ('completed', 'Completed', 1),
    ('achievements', 'Achievements', 1);

INSERT INTO schema_version (version, name, applied_at) VALUES (2, 'organizing', strftime('%s', 'now'));
