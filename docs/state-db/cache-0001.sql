-- cache.db migration 0001. File: $XDG_CACHE_HOME/lutris-console/cache.db. Disposable: deleting it
-- loses only cached answers, never user data. A schema bump drops and recreates it.
-- Connection setup, every connection (two fetch workers write at once, so the wait matters):
--   PRAGMA journal_mode = WAL; PRAGMA busy_timeout = 5000;
-- Every timestamp is unix seconds UTC (INTEGER).

CREATE TABLE cache_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
INSERT INTO cache_meta VALUES ('schema', '1');

-- Answers of extension methods (metadata.get, achievements.get, panels.get, library.list pages).
-- Key: (ext_id, ext_major, method, game_key, request_hash). The request hash covers the params
-- that change the answer (wanted fields, locale), not the game name.
CREATE TABLE ext_cache (
    ext_id       TEXT    NOT NULL,
    ext_major    INTEGER NOT NULL,
    method       TEXT    NOT NULL,
    game_key     TEXT    NOT NULL DEFAULT '',
    request_hash TEXT    NOT NULL,
    status       TEXT    NOT NULL CHECK (status IN ('ok', 'absent', 'error')),
    payload      TEXT,                          -- JSON result; NULL for absent/error
    fetched_at   INTEGER NOT NULL,
    expires_at   INTEGER NOT NULL,              -- after this: refresh in the background, keep showing
    stale_until  INTEGER NOT NULL,              -- after this: drop (default fetched_at + 30 days)
    etag         TEXT,
    error        TEXT,
    PRIMARY KEY (ext_id, ext_major, method, game_key, request_hash)
);
CREATE INDEX ext_cache_expiry ON ext_cache (stale_until);

-- Brokered HTTP (host.http with cache): by URL and the request headers that matter.
CREATE TABLE http_cache (
    ext_id     TEXT NOT NULL,
    url_hash   TEXT NOT NULL,
    status     INTEGER NOT NULL,
    headers    TEXT NOT NULL,                   -- JSON, kept small
    body       BLOB,
    etag       TEXT,
    fetched_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL,
    PRIMARY KEY (ext_id, url_hash)
);

-- Media files on disk under $XDG_CACHE_HOME/lutris-console/media/<sha256>.<ext>, content addressed.
CREATE TABLE media_cache (
    sha256     TEXT PRIMARY KEY,
    mime       TEXT NOT NULL,
    bytes      INTEGER NOT NULL,
    width      INTEGER,
    height     INTEGER,
    last_used  INTEGER NOT NULL
);
CREATE TABLE media_ref (
    game_key   TEXT NOT NULL,
    role       TEXT NOT NULL,                   -- cover logo hero banner icon screenshot trailer snap manual
    ordinal    INTEGER NOT NULL DEFAULT 0,
    source     TEXT NOT NULL,
    url        TEXT,
    sha256     TEXT REFERENCES media_cache (sha256),
    status     TEXT NOT NULL CHECK (status IN ('ok', 'absent', 'error')),
    fetched_at INTEGER NOT NULL,
    PRIMARY KEY (game_key, role, ordinal, source)
);
