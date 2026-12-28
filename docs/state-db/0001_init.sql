-- state.db migration 0001: schema bookkeeping and the stable game identity.
-- File: $XDG_DATA_HOME/lutris-console/state.db (never in ~/.config/lutris, never in the cache).
-- Connection setup, every connection:
--   PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON; PRAGMA busy_timeout = 5000;
-- Who opens this file: the console (the main writer) and the `lco-ext` commands that use the real
-- extension folders (`install`, `remove`, `list`, `enable`, `disable`; `lco-ext run` and `check`
-- use a scratch folder). They go through the same code (`StateDb::open`): the same pragmas, and the
-- same migration if the file is older, so an `lco-ext install` while the console runs can migrate
-- and write a state.db.bak-v<old> copy. `lco-theme` never opens it. A second process is a short
-- writer (extension rows); the 5 s busy timeout covers the wait. Migrations run in one
-- transaction each, after a copy of the file to state.db.bak-v<old> (the three newest are kept).
-- Rolling backup: at start and then daily, an integrity-checked `VACUUM INTO` copy
-- state.db.daily-<YYYYMMDD> (the seven newest are kept). A file that cannot be read is moved to
-- state.db.bad and the newest valid daily or migration copy is restored before a fresh file is made.
-- Every timestamp in this database is unix seconds UTC (INTEGER); durations are seconds.

CREATE TABLE schema_version (
    version    INTEGER PRIMARY KEY,
    name       TEXT    NOT NULL,
    applied_at INTEGER NOT NULL            -- unix seconds
);

-- One row per game the console has ever seen. game_key is what every other table and every
-- theme callback uses. It is minted once ("g1-" + 16 hex chars from the OS random source) and
-- never derived from a Lutris id, so a reused Lutris id gets a new key.
CREATE TABLE game_identity (
    game_key       TEXT PRIMARY KEY,
    source         TEXT NOT NULL,           -- 'lutris' or a library-source id
    source_id      TEXT NOT NULL,           -- Lutris games.id as text, or the source's external id
    fingerprint    TEXT NOT NULL,           -- see docs/phase3-spec.md section 7.2
    slug           TEXT NOT NULL DEFAULT '',
    name           TEXT NOT NULL DEFAULT '',
    first_seen     INTEGER NOT NULL,
    last_seen      INTEGER NOT NULL,
    state          TEXT NOT NULL DEFAULT 'active'
                   CHECK (state IN ('active', 'missing', 'retired')),
    missing_since  INTEGER,
    missing_scans  INTEGER NOT NULL DEFAULT 0   -- consecutive scans without the game
);
-- At most one active identity per (source, source_id): the live game behind a Lutris id.
CREATE UNIQUE INDEX game_identity_active ON game_identity (source, source_id) WHERE state = 'active';
CREATE INDEX game_identity_fingerprint ON game_identity (source, fingerprint);

-- When duplicates merge (phase 8) or a key is replaced, the old key keeps resolving.
CREATE TABLE game_key_alias (
    old_key    TEXT PRIMARY KEY,
    new_key    TEXT NOT NULL REFERENCES game_identity (game_key),
    reason     TEXT NOT NULL,               -- 'merge' | 'split' | 'rekey'
    created_at INTEGER NOT NULL
);

-- Small app-level values: last orphan sweep, last seen Lutris DB signature...
CREATE TABLE kv (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

-- Theme-private persistent values behind the ThemeStore global.
CREATE TABLE theme_store (
    theme_id TEXT NOT NULL,
    key      TEXT NOT NULL,
    value    TEXT NOT NULL,
    PRIMARY KEY (theme_id, key)
);

INSERT INTO schema_version (version, name, applied_at) VALUES (1, 'init', strftime('%s', 'now'));
