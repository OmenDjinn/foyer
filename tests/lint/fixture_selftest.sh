#!/bin/bash
# Self-test of tests/fixture/build_fixture.py --games N and --yml-shapes (spec 10 intro, 10.1, 10.7).
# Builds four small fixtures in target/gate-selftest/fixture-* (never in the real home) and checks:
#   --games: the same seed and epoch give the same rows; another seed gives other rows; ids 901001..;
#            "Local Multiplayer" has exactly 12 games; without --games the base set is unchanged (9 games)
#   --yml-shapes: five shapes, each a pga row and a game file, the pristine copy byte-identical,
#            the three Lutris-made files are Lutris's own dump, the raw ones keep their parts
# Prints PASS fixture-games-seeded and PASS fixture-yml-shapes (labels, not spec ids).
set -u
ROOT=$(cd "$(dirname "$0")/../.." && pwd -P); cd "$ROOT" || exit 2
# canonical paths (G-42): build_fixture.py and isolate.sh write canonical paths, and through a link
# in the home folder the path as typed would differ
W=$(readlink -m "${LCO_SELFTEST_DIR:-$ROOT/target/gate-selftest}/fixture"); mkdir -p "$W"
UNSET=(-u WAYLAND_DISPLAY -u DISPLAY -u DBUS_SESSION_BUS_ADDRESS -u PULSE_SERVER -u PIPEWIRE_REMOTE)
EPOCH=1795210000
build() { # name args...
  local name=$1; shift
  env "${UNSET[@]}" python3 -I tests/fixture/build_fixture.py "$W/$name" --mode synthetic --epoch $EPOCH --force "$@" \
    >"$W/$name.log" 2>&1 || { echo "FAIL fixture: build $name failed (see $W/$name.log)"; exit 1; }
}
build a --games 60 --yml-shapes
build b --games 60 --yml-shapes
build c --games 60 --seed 1
build d
python3 -I - "$W" <<'PY'
import hashlib, json, os, pwd, sqlite3, sys
REAL_HOME = pwd.getpwuid(os.getuid()).pw_dir
import yaml
w = sys.argv[1]
bad = []
def rows(fx):
    db = sqlite3.connect(f"file:{w}/{fx}/data/lutris/pga.db?mode=ro", uri=True)
    games = db.execute("select id, name, slug, runner, playtime, lastplayed, year, configpath, service, service_id,"
                       " installed from games order by id").fetchall()
    links = db.execute("select gc.game_id, c.name from games_categories gc join categories c on c.id = gc.category_id"
                       " order by 1, 2").fetchall()
    cats = [r[0] for r in db.execute("select name from categories order by name")]
    return games, links, cats
a, b, c, d = (rows(x) for x in "abcd")
if a != b:
    bad.append("the same seed and epoch gave different rows")
gen = lambda r: [g for g in r[0] if g[0] >= 901001]
if [g[1] for g in gen(a)] == [g[1] for g in gen(c)]:
    bad.append("--seed 1 gave the same names as the default seed")
ids = [g[0] for g in gen(a)]
if ids != list(range(901001, 901061)):
    bad.append(f"--games 60 ids are not 901001..901060: {ids[:3]}..{ids[-3:]}")
lm = [gid for gid, name in a[1] if name == "Local Multiplayer"]
if len(lm) != 12 or any(gid < 901001 for gid in lm):
    bad.append(f"Local Multiplayer has {len(lm)} games, want 12 generated ones")
runners = {g[3] for g in gen(a)}
if not {"linux", "wine", "steam"} <= runners:
    bad.append(f"runners of --games: {sorted(runners)}")
if any(g[0] >= 900100 for g in d[0]) or len(d[0]) != 9:
    bad.append(f"a fixture without --games/--yml-shapes has {len(d[0])} games, want the base 9")
if os.path.exists(f"{w}/d/yml-shapes") or os.path.exists(f"{w}/c/yml-shapes"):
    bad.append("yml-shapes/ exists without --yml-shapes")
# Lutris's own reader sees the hidden and favourite rows of --games through its category names
if not any(name == ".hidden" for gid, name in a[1] if gid >= 901001):
    bad.append("no generated game is hidden")
print("PASS fixture-games-seeded" if not bad else "\n".join("FAIL fixture: " + x for x in bad))
bad2 = []
fx = f"{w}/a"
man = json.load(open(f"{fx}/yml-shapes/shapes.json"))
if sorted(man) != ["comment", "linux", "steam", "steam-junk", "wine"]:
    bad2.append(f"shapes: {sorted(man)}")
rowmap = {g[0]: g for g in a[0]}
for shape, m in man.items():
    copy = open(f"{fx}/yml-shapes/{shape}.yml", "rb").read()
    live = open(m["game_file"], "rb").read()
    if copy != live or hashlib.sha256(copy).hexdigest() != m["sha256"]:
        bad2.append(f"{shape}: the pristine copy differs from the game file or its sha256")
    if not m["game_file"].startswith(f"{fx}/data/lutris/games/"):
        bad2.append(f"{shape}: game file outside the fixture: {m['game_file']}")
    r = rowmap.get(m["id"])
    if not r or r[7] != m["configpath"] or r[3] != m["runner"]:
        bad2.append(f"{shape}: no matching pga row for id {m['id']}")
    text = copy.decode()
    if REAL_HOME in text:
        bad2.append(f"{shape}: holds the real home {REAL_HOME}")
    if m["made_by"] == "lutris":
        if yaml.safe_dump(yaml.safe_load(text), default_flow_style=False) != text:
            bad2.append(f"{shape}: not the bytes Lutris's write_yaml_to_file makes")
want = {"steam-junk": ["null: {}", "system: {}"], "comment": ["# written by hand"]}
for shape, parts in want.items():
    text = open(f"{fx}/yml-shapes/{shape}.yml").read()
    for p in parts:
        if p not in text:
            bad2.append(f"{shape}: lost {p!r}")
if yaml.safe_load(open(f"{fx}/yml-shapes/steam.yml"))["steam"]["args"] != "-silent":
    bad2.append("steam: no runner-level args")
print("PASS fixture-yml-shapes" if not bad2 else "\n".join("FAIL fixture: " + x for x in bad2))
sys.exit(1 if bad or bad2 else 0)
PY
