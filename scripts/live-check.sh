#!/bin/bash
# The undo list of the live round (spec 11, "L6 is gone", final step; D87): what changed against the L0
# safety copy. It reads only; it changes and deletes nothing.
#
#   scripts/live-check.sh <folder> [--throwaway NAME] [--expect-category NAME]...
#
#   --throwaway NAME         the round's throwaway game (default "LCO Throwaway")
#   --expect-category NAME   a category the round made (default "LCO Round"; give it again for each name,
#                            e.g. the new name after the rename of L1)
#
# It prints
#   (a) the games/*.yml that differ from the copy: only the throwaway's files may appear;
#   (b) the games rows that differ: an added row only for the throwaway, a changed row only in playtime
#       and lastplayed (a game played during the round);
#   (c) the categories added or removed by name: only the expected ones may be added, none removed;
#   (d) the state.db rows added, per table (a table whose columns changed is named, not compared);
#   (e) the category links added or removed, grouped by category name, with the game ids: only links
#       of the expected categories and one .hidden link (the game hidden in L1, gone after the unhide).
# then the undo choices. Exit 0 when nothing unexpected changed, 1 when something did, 2 usage.
set -u
LIVE_NAME=live-check.sh
# shellcheck source=scripts/live-lib.sh
. "$(dirname "$(readlink -f "$0")")/live-lib.sh"

usage="usage: scripts/live-check.sh <folder> [--throwaway NAME] [--expect-category NAME]..."
F= THROWAWAY="LCO Throwaway" EXPECT=()
while [[ $# -gt 0 ]]; do
  case $1 in
    --throwaway) [[ $# -ge 2 ]] || live_die "$usage" 2; THROWAWAY=$2; shift 2 ;;
    --expect-category) [[ $# -ge 2 ]] || live_die "$usage" 2; EXPECT+=("$2"); shift 2 ;;
    -*) live_die "$usage" 2 ;;
    *) [[ -z $F ]] || live_die "$usage" 2; F=$1; shift ;;
  esac
done
[[ -n $F && -d $F ]] || live_die "$usage" 2
[[ ${#EXPECT[@]} -gt 0 ]] || EXPECT=("LCO Round")
F=$(realpath -- "$F")
live_is_copy "$F" || live_die "$F is not a safety copy made by scripts/live-backup.sh" 1
live_paths
[[ $(live_info "$F" lutris_dir) == "$LUTRIS_DIR" ]] || live_die "$F was made from $(live_info "$F" lutris_dir), not $LUTRIS_DIR" 1

mapfile -t YML < <(live_yml_diff "$F/games" "$LUTRIS_DIR/games")
LIVE_YML=$(printf '%s\n' "${YML[@]}") python3 -I - "$F" "$LUTRIS_DIR" "$CONSOLE_DIR" "$THROWAWAY" "${EXPECT[@]}" <<'PY'
import os, re, sqlite3, sys, urllib.parse

copy, lutris, console, throwaway, expect = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4], sys.argv[5:]
yml = [l.split(" ", 1) for l in os.environ.get("LIVE_YML", "").splitlines() if l.strip()]
errors = 0


def say(ok, text):
    global errors
    if not ok:
        errors += 1
    print(("  ok    " if ok else "  ERROR ") + text)


def ro(path):
    """Read without writing beside the file: immutable when no -wal or -journal says it is in use."""
    uri = "file:" + urllib.parse.quote(path, safe="/") + "?mode=ro"
    if not (os.path.exists(path + "-wal") or os.path.exists(path + "-journal")):
        uri += "&immutable=1"
    return sqlite3.connect(uri, uri=True)


real = ro(os.path.join(lutris, "pga.db"))
old = ro(os.path.join(copy, "pga.db"))


def rows(db, sql, params=()):
    return db.execute(sql, params).fetchall()


tw = rows(real, "SELECT id, slug FROM games WHERE name = ?", (throwaway,))
tw_ids = {r[0] for r in tw}
tw_slugs = {r[1] for r in tw if r[1]} | {re.sub(r"[^a-z0-9]+", "-", throwaway.lower()).strip("-")}


def throwaways(name):
    stem = name[:-4] if name.endswith(".yml") else name
    return any(re.fullmatch(re.escape(s) + r"-\d+", stem) for s in tw_slugs)


print("(a) game files against the copy:")
if not yml:
    print("  none differ")
for what, name in yml:
    mine = throwaways(name)
    say(mine, f"{what} {name}" + (" (the throwaway's)" if mine else ""))

print("(b) games rows:")
cols_real = [r[1] for r in rows(real, "PRAGMA table_info(games)")]
cols_old = [r[1] for r in rows(old, "PRAGMA table_info(games)")]
cols = [c for c in cols_old if c in cols_real]
sel = "SELECT " + ", ".join('"%s"' % c for c in cols) + " FROM games"
now = {r[cols.index("id")]: dict(zip(cols, r)) for r in rows(real, sel)}
was = {r[cols.index("id")]: dict(zip(cols, r)) for r in rows(old, sel)}
n = 0
for gid in sorted(set(now) | set(was)):
    a, b = was.get(gid), now.get(gid)
    if a is None:
        n += 1
        say(gid in tw_ids, f"added {gid} {b['name']!r}" + (" (the throwaway)" if gid in tw_ids else ""))
    elif b is None:
        n += 1
        say(False, f"removed {gid} {a['name']!r}")
    else:
        diff = [c for c in cols if a[c] != b[c]]
        if diff:
            n += 1
            played = set(diff) <= {"playtime", "lastplayed"}
            say(played, f"{'played' if played else 'changed'} {gid} {b['name']!r}: {', '.join(diff)}")
if not n:
    print("  none differ")

print("(c) categories:")
cat_now = {r[0] for r in rows(real, "SELECT name FROM categories")}
cat_was = {r[0] for r in rows(old, "SELECT name FROM categories")}
for name in sorted(cat_now - cat_was):
    say(name in expect, f"added {name!r}" + (" (made by the round)" if name in expect else ""))
for name in sorted(cat_was - cat_now):
    say(False, f"removed {name!r}")
if cat_now == cat_was:
    print("  none added or removed")

print("(d) state.db rows added:")
s_now, s_old = os.path.join(console, "state.db"), os.path.join(copy, "state.db")
if not (os.path.exists(s_now) and os.path.exists(s_old)):
    print("  not compared: " + ("no state.db in the copy" if not os.path.exists(s_old) else "no state.db at " + s_now))
else:
    sn, so = ro(s_now), ro(s_old)
    q = "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name"
    t_now, t_old = [r[0] for r in rows(sn, q)], {r[0] for r in rows(so, q)}
    sn.execute("ATTACH DATABASE ? AS old", ("file:" + urllib.parse.quote(s_old, safe="/") + "?mode=ro&immutable=1",))
    any_added = False
    for t in t_now:
        c_now = [r[1] for r in rows(sn, 'PRAGMA main.table_info("%s")' % t)]
        if t not in t_old:
            k = rows(sn, 'SELECT COUNT(*) FROM main."%s"' % t)[0][0]
            print(f"  {t}: {k} (a new table)")
            any_added = any_added or k > 0
            continue
        c_old = [r[1] for r in rows(sn, 'PRAGMA old.table_info("%s")' % t)]
        if c_now != c_old:
            print(f"  {t}: its columns changed (a migration), not compared")
            continue
        k = rows(sn, 'SELECT COUNT(*) FROM (SELECT * FROM main."%s" EXCEPT SELECT * FROM old."%s")' % (t, t))[0][0]
        if k:
            print(f"  {t}: {k}")
            any_added = True
    if not any_added:
        print("  none")

print("(e) category links:")
q = "SELECT c.name, gc.game_id FROM games_categories gc JOIN categories c ON c.id = gc.category_id"
l_now, l_was = set(rows(real, q)), set(rows(old, q))
added, removed = sorted(l_now - l_was), sorted(l_was - l_now)
hidden_added = [g for c, g in added if c == ".hidden"]
for name in sorted({c for c, _ in added} | {c for c, _ in removed}):
    plus = [g for c, g in added if c == name]
    minus = [g for c, g in removed if c == name]
    text = f"{name!r}: " + ", ".join(
        x for x in (f"+{len(plus)} ({' '.join(map(str, plus))})" if plus else "",
                    f"-{len(minus)} ({' '.join(map(str, minus))})" if minus else "") if x)
    ok = not minus and (name in expect or (name == ".hidden" and len(hidden_added) <= 1))
    say(ok, text)
if not added and not removed:
    print("  none added or removed")

print("undo list (nothing is deleted without you):")
if tw_ids:
    print(f"  * delete {throwaway!r} (ids {' '.join(map(str, sorted(tw_ids)))}) in Lutris itself, not in the console")
for name in sorted(cat_now - cat_was):
    print(f"  * delete the category {name!r}")
if hidden_added:
    print(f"  * unhide game {' '.join(map(str, hidden_added))} (Main menu > Hidden games)")
for what, name in yml:
    if what != "added" and throwaways(name):
        print(f"  * put back games/{name} from the copy (scripts/live-restore.sh puts back changed game files)")
print(f"errors: {errors}")
sys.exit(1 if errors else 0)
PY
