# SPDX-License-Identifier: GPL-3.0-only
"""pga.db, read only (spec 4.4 `schema`, review 1; safety-11a). Lutris's own `db_cursor` is a plain
read-write connect followed by a commit and would create an empty pga.db; this module opens its own
`file:<path>?mode=ro` connection and refuses when the file is absent, so the helper never writes pga.db."""

import os
import sqlite3
from urllib.parse import quote

from .wire import Refusal


def game_row(db_path, lutris_id):
    """The games row of `lutris_id` as a dict, or a refusal. Refuses (not-installed) when pga.db is absent
    or the game is not in it."""
    if not os.path.isfile(db_path):
        raise Refusal("not-installed", "pga.db not found at %s" % db_path)
    uri = "file:%s?mode=ro" % quote(os.path.realpath(db_path))
    conn = sqlite3.connect(uri, uri=True, timeout=5.0)
    try:
        conn.row_factory = sqlite3.Row
        row = conn.execute(
            "SELECT id, name, slug, runner, configpath, installed, directory FROM games WHERE id = ?",
            (int(lutris_id),),
        ).fetchone()
    finally:
        conn.close()
    if row is None:
        raise Refusal("not-installed", "game %d is not in pga.db" % int(lutris_id))
    return dict(row)
