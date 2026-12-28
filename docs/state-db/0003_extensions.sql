-- state.db migration 0003: extension host state that must survive restarts.
-- Settings values live in ~/.config/lutris-console/extensions/<id>.toml; secrets live in the
-- Secret Service (never here). The disposable cache is a different file (cache.db, cache-0001.sql).

CREATE TABLE ext_state (
    ext_id          TEXT PRIMARY KEY,
    enabled         INTEGER NOT NULL DEFAULT 0,
    disabled_reason TEXT NOT NULL DEFAULT '',   -- '' | 'user' | 'crash-loop' | 'incompatible' | 'consent'
    failures        INTEGER NOT NULL DEFAULT 0, -- consecutive; reset by a good call
    last_failure_at INTEGER,
    last_error      TEXT NOT NULL DEFAULT ''
);

-- What the user agreed to. A changed permission set means a different hash: consent is asked again.
CREATE TABLE ext_consent (
    ext_id      TEXT PRIMARY KEY,
    version     TEXT NOT NULL,
    perms_hash  TEXT NOT NULL,                  -- sha256 of the canonical permissions table
    granted_at  INTEGER NOT NULL
);

-- Events that must not be lost (game.stopped): kept until the extension acknowledges them.
CREATE TABLE ext_event_queue (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    ext_id       TEXT NOT NULL,
    event        TEXT NOT NULL,
    payload      TEXT NOT NULL,                 -- JSON
    created_at   INTEGER NOT NULL,
    attempts     INTEGER NOT NULL DEFAULT 0,
    last_attempt INTEGER,
    delivered_at INTEGER
);
CREATE INDEX ext_event_queue_pending ON ext_event_queue (ext_id, delivered_at);

-- Small private values an extension keeps through host.state.get/set (limit 64 KiB per extension).
CREATE TABLE ext_kv (
    ext_id TEXT NOT NULL,
    key    TEXT NOT NULL,
    value  TEXT NOT NULL,
    PRIMARY KEY (ext_id, key)
);

-- Games reported by library sources, kept so the library shows them offline.
CREATE TABLE library_record (
    source        TEXT NOT NULL,                -- library source id
    external_id   TEXT NOT NULL,
    game_key      TEXT REFERENCES game_identity (game_key),
    record        TEXT NOT NULL,                -- JSON GameRecord as last reported
    fetched_at    INTEGER NOT NULL,
    missing_scans INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (source, external_id)
);

INSERT INTO schema_version (version, name, applied_at) VALUES (3, 'extensions', strftime('%s', 'now'));
