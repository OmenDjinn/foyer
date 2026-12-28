#!/usr/bin/env python3
"""Check that the documents say what the code does (hardening pass, area docs).

    scripts/check-docs.py [--strict] [ROOT]   ROOT defaults to the repository this script is in

--strict is the gate on the merged tree (tests/check-all.sh): a pointer to a record file that is absent fails
(on an area branch the other areas' records are not there yet), and the word 'frozen' for a contract fails.

Exit 0 when every check passes. Each check is a claim a finding of the review found false once;
the check fails on the text as it was at 3e41f80. Checks:
  links       every relative Markdown link points at a file that exists
  retry       the focus retry in docs/phase2-spec.md is the FOCUS_RETRY of hub.rs
  config      the keys of the config block in docs/manual.md are exactly the fields of lco_core::Config
  padevent    every PadEvent variant is named in docs/api.md
  stale       text that was wrong and must not come back (Ctrl+Q, LCO_TOKENS_FILE, SDL_ stripped, frozen, ...)
  ledger      docs/final-round.md has a row for every phase 3 id (r3 to r18, unnumbered) of the external ledger (docs/hardening/ledger-snapshot.json, a copy of the
              frozen LEDGER.json; $LCO_LEDGER overrides; fails when it cannot be read, unless LCO_LEDGER_SKIP=1 or LCO_ALLOW_NO_LEDGER=1)
  fates       every fate 'see docs/hardening/X.md' has a row with an outcome in that file (docs.md always;
              the other areas' files when they are present)
  tests       every long snake_case name in backticks in docs/hardening/core.md, tests.md and every r2-*.md exists in the code, tests or scripts
              (a name followed by ... or ending in _ is a prefix)
  paths       backticked repo paths in the main documents exist, or the line says planned / not written
  kinds       the field kinds in the table of docs/phase3-spec.md 5.2 are those of docs/extensions/reference.md section 4
  fixeddoc    every final-round fate that says fixed-doc has an outcome row in its area's record (when the record is in the tree)
  asks        every sentence of a phase row's 'what I need from you' cell in PLAN.md is covered by the rows of docs/final-round.md
              sections 1 to 3 that name that phase (words of 6 or more letters)
  crates      docs/third-party-crates.md lists exactly the packages of Cargo.lock, each linked crate with a licence and
              a source; a licence that asks for the source (MPL) has it in docs/third-party.md, which names no dropped phase.
              Its table "In vendor/" has exactly the crates that lie in vendor/, as their Cargo.toml says; Cargo.lock takes
              them from there; each has its licence files, and docs/third-party.md names it
  finalround  docs/final-round.md: Q, T and S ids are unique, and the stated totals of the live tests equal the sum of the Time column
  outcomes    an id that is open in one r2 record and closed in another says 'see <file>' on the open row
  selftest    the stale-text rules flag a list of rewordings of the wrong claims (and let the true sentences pass)

The documents and the code in vendor/ are other people's and are not read (its README.md is ours).
"""
import json
import os
import re
import subprocess
import sys
import tomllib

ARGS = [a for a in sys.argv[1:] if not a.startswith("--")]
STRICT = "--strict" in sys.argv[1:]
ROOT = os.path.abspath(ARGS[0]) if ARGS else os.path.abspath(
    os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
# the reviewer session has ended, its ledger is frozen after round 30: a copy lives in the repository
LEDGER = os.environ.get("LCO_LEDGER", os.path.join(ROOT, "docs/hardening/ledger-snapshot.json"))
fails = []


def read(rel):
    with open(os.path.join(ROOT, rel), encoding="utf-8") as f:
        return f.read()


def fail(check, msg):
    fails.append(f"[{check}] {msg}")


def md_files():
    out = []
    for base, dirs, files in os.walk(ROOT):
        dirs[:] = [d for d in dirs if d not in ("target", ".git", ".worktrees", "node_modules")]
        if base == os.path.join(ROOT, "vendor"):
            dirs[:] = []
        for f in files:
            if f.endswith(".md"):
                out.append(os.path.relpath(os.path.join(base, f), ROOT))
    return sorted(out)


def slug(heading):
    """GitHub-style anchor of a heading."""
    s = re.sub(r"[`*_]", "", heading.strip().lower())
    s = re.sub(r"[^\w\- ]", "", s)
    return s.replace(" ", "-")


def anchors(rel):
    text = re.sub(r"```.*?```", "", read(rel), flags=re.S)
    return {slug(m.group(1)) for m in re.finditer(r"^#{1,6}\s+(.*)$", text, flags=re.M)}


def check_links():
    for rel in md_files():
        text = re.sub(r"```.*?```", "", read(rel), flags=re.S)
        for m in re.finditer(r"\]\(([^)\s]+)\)", text):
            t = m.group(1)
            if t.startswith(("http:", "https:", "mailto:")):
                continue
            p, _, frag = t.partition("#")
            target = os.path.normpath(os.path.join(ROOT, os.path.dirname(rel), p)) if p else os.path.join(ROOT, rel)
            if not os.path.exists(target):
                fail("links", f"{rel}: broken link {t}")
            elif frag and target.endswith(".md") and frag.lower() not in anchors(os.path.relpath(target, ROOT)):
                fail("links", f"{rel}: no heading for anchor {t}")


def check_retry():
    hub = read("crates/lco-ui/src/hub.rs")
    m = re.search(r"const FOCUS_RETRY: Duration = Duration::from_millis\((\d+)\)", hub)
    if not m:
        fail("retry", "FOCUS_RETRY not found in hub.rs")
        return
    ms = m.group(1)
    spec = read("docs/phase2-spec.md")
    if f"{ms} ms" not in spec:
        fail("retry", f"docs/phase2-spec.md does not mention the {ms} ms focus retry")
    if re.search(r"again after 300 ms", spec):
        fail("retry", "docs/phase2-spec.md still says the retry is 300 ms")


def check_config():
    src = read("crates/lco-core/src/config.rs")
    body = re.search(r"pub struct Config \{(.*?)\n\}", src, flags=re.S).group(1)
    fields = set(re.findall(r"pub (\w+):", body))
    manual = read("docs/manual.md")
    block = re.search(r"config\.toml`, all keys optional:\n\n((?:    .*\n)+)", manual)
    if not block:
        fail("config", "docs/manual.md: config block not found")
        return
    keys = set(re.findall(r"^    (\w+)\s*=", block.group(1), flags=re.M))
    if keys != fields:
        fail("config", f"docs/manual.md config keys {sorted(keys)} differ from Config fields {sorted(fields)}")


def check_padevent():
    src = read("crates/lco-input/src/lib.rs")
    body = re.search(r"pub enum PadEvent \{(.*?)\n\}", src, flags=re.S).group(1)
    body = re.sub(r"///.*", "", body)
    variants = re.findall(r"^    ([A-Z]\w*)", body, flags=re.M)
    api = read("docs/api.md")
    for v in variants:
        if not re.search(r"\b" + v + r"\b", api):
            fail("padevent", f"docs/api.md does not name PadEvent::{v}")


def check_guide_version():
    """The guide's 'theme API X.Y' is the api-major and api-minor of api.slint."""
    api = read("themes/lco/api.slint")
    mj = re.search(r"in property <int> api-major:\s*(\d+)", api)
    mn = re.search(r"in property <int> api-minor:\s*(\d+)", api)
    g = re.search(r"theme API (\d+\.\d+)", read("docs/themes/guide.md"))
    if not (mj and mn and g):
        fail("guide-version", "cannot find the api version in api.slint or the guide")
    elif g.group(1) != f"{mj.group(1)}.{mn.group(1)}":
        fail("guide-version", f"docs/themes/guide.md says theme API {g.group(1)}, api.slint is {mj.group(1)}.{mn.group(1)}")


NEG = r"(?:no|missing|lacks?|lacking|without|unsupported|absent|unavailable|impossible|cannot|can't|neither|nor|not (?:yet|available|supported|implemented|possible)|does(?: not|n't)|\w+n't)"
BACKDROP = r"(?:backdrop[- ]blur|blur[- ]behind)"
NEAR = re.compile(r"\b" + NEG + r"[ ]+(?:[\w-]+[ ]+){0,4}" + BACKDROP + "|" + BACKDROP + r"[:,;]?[ ]+(?:[\w-]+[ ]+){0,5}\b" + NEG + r"\b", re.I)


def wrong_backdrop(line):
    """A negation within a few words of 'backdrop blur'. Exempt: a correction mark, or a match that
    names the software renderer within 120 characters before it (that claim is true)."""
    if re.search(r"\[wrong: see correction", line, re.I):
        return False
    for m in NEAR.finditer(line):
        if not re.search(r"software", line[max(0, m.start() - 120):m.end()], re.I):
            return True
    return False


_SECS = r"(?:30|thirty)[\s-]*(?:s|secs?|seconds?|-second)\b"
IDLE30 = re.compile(r"\b" + _SECS + r"[^.\n]{0,40}\bidle\b|\bidle\b[^.\n]{0,40}\b" + _SECS + r"|\bafter[ ]+" + _SECS, re.I)


def idle30(line):
    """A promise that the console stops after 30 seconds of idle (no code does)."""
    return bool(IDLE30.search(line))


def check_selftest():
    """The rules above are regexes over wordings; these sentences keep them honest (r2 P2-regex-gap)."""
    must_flag_blur = ["Slint cannot do backdrop blur", "backdrop blur is absent in Slint", "backdrop blur unavailable",
                      "backdrop blur is impossible", "Backdrop blur: not yet in Slint", "Slint has no backdrop blur",
                      "Slint ships neither backdrop blur nor shadows", "Slint does not support backdrop blur", "Slint has no blur-behind",
                      "blur-behind isn't supported", "Slint can't blur behind"]
    must_pass_blur = ["Skia and femtovg draw backdrop blur, the software renderer does not",
                      "Slint 1.19 has backdrop blur on a Rectangle", "[wrong: see correction] Slint has no backdrop blur"]
    for t in must_flag_blur:
        if not wrong_backdrop(t):
            fail("selftest", f"wrong_backdrop lets this through: {t!r}")
    for t in must_pass_blur:
        if wrong_backdrop(t):
            fail("selftest", f"wrong_backdrop flags a true sentence: {t!r}")
    must_flag_idle = ["stop after 30s idle", "idle for 30 s then stops", "a 30-second idle timeout", "after thirty seconds",
                      "after 30 seconds of idle", "30 s idle stop", "stops after 30 seconds idle"]
    must_pass_idle = ["the 30 s UI watchdog aborts a frozen UI", "a 300 ms dwell", "idle CPU is measured over 60 s",
                      "hold Select and Start for 3 s"]
    for t in must_flag_idle:
        if not idle30(t):
            fail("selftest", f"idle30 lets this through: {t!r}")
    for t in must_pass_idle:
        if idle30(t):
            fail("selftest", f"idle30 flags a true sentence: {t!r}")


def unpublished(rel):
    """The research notes are not part of the public repository."""
    return rel.startswith("research/") and not os.path.exists(os.path.join(ROOT, rel))


def check_stale():
    rules = [
        ("README.md", r"LCO_TOKENS_FILE", "README mentions LCO_TOKENS_FILE (no code reads it)"),
        ("docs/manual.md", r"LCO_TOKENS_FILE", "docs/manual.md mentions LCO_TOKENS_FILE (no code reads it)"),
        ("README.md", r"\(read-only\)", "README says the library is read-only (favourites and hidden are written)"),
        ("docs/manual.md", r"\(read-only\)", "docs/manual.md says the library is read-only (favourites and hidden are written)"),
        ("docs/phase1-spec.md", r"Ctrl\+Q", "phase1-spec mentions a Ctrl+Q that does not exist"),
        ("docs/api.md", r"drops SLINT_\*, SDL_\*", "api.md says clean_env drops SDL_* (it keeps them)"),
        ("docs/api.md", r"24 h reuse, 5 kept", "api.md still claims the 24 h backup reuse for the first write"),
        ("PLAN.md", r"written and frozen|contracts are written and frozen|Contracts \(frozen", "PLAN calls the contracts frozen"),
        ("PLAN.md", r"About 30 MB", "PLAN says the program uses about 30 MB"),
        ("PLAN.md", r"Idle redraws are zero", "PLAN says idle redraws are zero"),
        ("PLAN.md", r"Phase 3 is starting", "PLAN says phase 3 is starting"),
        ("PLAN.md", r"read-only, \s*It starts|reads your library straight from Lutris's database, read-only", "PLAN says Lutris is read-only"),
        ("PLAN.md", r"Review the 4 games that didn't match", "PLAN names a fixed number of unmatched games"),
        ("research/metadata/meta-synthesis.md", r"HLTB: enabled by default", "meta-synthesis turns HowLongToBeat on by default"),
        ("docs/phase2-spec.md", r"Decision \(focus-steal guard\):", "phase2-spec describes the old coarse focus guard"),
        # hardening round 2: the code changed these, the docs must not say the old thing
        ("docs/api.md", r"LUTRIS_CONSOLE_LAUNCHED=1", "api.md says the launch mark is =1 (it is <pid>:<start time>)"),
        ("docs/api.md", r"`slug:<slug>:<runner>`; the config name", "api.md gives the fingerprint with the runner (it is slug:<slug>)"),
        ("docs/phase3-spec.md", r"else `slug:<slug>:<runner>`\.", "phase3-spec gives the fingerprint with the runner (it is slug:<slug>)"),
        ("README.md", r"--theme-dev (DIR|<dir>)", "README gives --theme-dev a folder (the flag takes none; lco-theme dev <dir> watches one)"),
        ("docs/building.md", r"--theme-dev (DIR|<dir>)", "docs/building.md gives --theme-dev a folder (the flag takes none; lco-theme dev <dir> watches one)"),
        ("README.md", r"perf/measure\.sh`? \(runs[^)]*--script", "README says measure.sh runs through --script (script-measure.sh does)"),
        ("docs/building.md", r"perf/measure\.sh`? \(runs[^)]*--script", "docs/building.md says measure.sh runs through --script (script-measure.sh does)"),
        ("docs/extensions/protocol.md", r"sandbox's network switch", "protocol.md says the sandbox has a network switch (it has no network at all)"),
        ("docs/hardening/core.md", r"LUTRIS_CONSOLE_LAUNCHED=1|slug, runner and config name ALL differ|`Held` is the OR \|", "core.md says the old launch mark, clean-up rule or Held rule"),
    ]
    for rel, pat, msg in rules:
        if not unpublished(rel) and re.search(pat, read(rel)):
            fail("stale", msg)
    # wrong claims that were corrected everywhere (r3-RT-7, r3-RT-8, r3-RT-14); the records that quote them are exempt
    exempt = ("docs/hardening/", "docs/final-round.md")
    texts = []
    for rel in md_files():
        if not rel.startswith(exempt):
            texts.append(rel)
    for base, dirs, files in os.walk(os.path.join(ROOT, "themes")):
        texts += [os.path.relpath(os.path.join(base, f), ROOT) for f in files if f.endswith(".slint")]
    for rel in texts:
        for n, line in enumerate(read(rel).splitlines(), 1):
            if wrong_backdrop(line):
                fail("stale", f"{rel}:{n}: says Slint has no backdrop blur (1.19 has it: Skia and femtovg draw it, the software renderer does not)")
            if re.search(r"safe-mode[^.\n]{0,80}not implemented", line, re.I):
                fail("stale", f"{rel}:{n}: says --safe-mode is not implemented (it starts the safe screen)")
            if idle30(line) and not re.search(r"dropped|not implemented|\bnot read\b", line, re.I):
                fail("stale", f"{rel}:{n}: promises a 30 s idle stop no code implements")
            if re.search(r"cap animation at 60 fps|trailer capped at 30 fps", line, re.I):
                fail("stale", f"{rel}:{n}: promises a frame-rate cap no code applies")
            if "anim_hz_cap" in line and not re.search(r"dropped|superseded|not read|has no", line):
                fail("stale", f"{rel}:{n}: anim_hz_cap used as a live key")
            if re.search(r"easing curves must be literals", line):
                fail("stale", f"{rel}:{n}: says easing curves must be literals (easing is a property type)")
    # things that must be there
    must = [
        ("docs/phase3-spec.md", r"fill_missing_struct_fields", "phase3-spec 5.7 does not say what the interpreter checks"),
        ("docs/phase3-spec.md", r"Core field table", "phase3-spec 5.2 has no field id to group table"),
        ("research/themes/console-spec-ps4.md", r"idle flag", "console-spec-ps4 lacks the ambient animation rule"),
        ("research/themes/console-spec-ps5.md", r"idle flag", "console-spec-ps5 lacks the ambient animation rule"),
        ("research/themes/console-spec-switch.md", r"idle flag", "console-spec-switch lacks the ambient animation rule"),
        ("research/themes/console-spec-xbox360.md", r"idle flag", "console-spec-xbox360 lacks the ambient animation rule"),
        ("PLAN.md", r"What may still change", "PLAN has no section on what may still change"),
        ("PLAN.md", r"Decisions and defaults", "PLAN has no decisions and defaults section"),
        ("docs/manual.md", r"config\.toml\.bad", "docs/manual.md does not mention config.toml.bad"),
        ("docs/final-round.md", r"Fate of every review finding", "final-round has no fate table"),
    ]
    for rel, pat, msg in must:
        if not unpublished(rel) and (not os.path.exists(os.path.join(ROOT, rel)) or not re.search(pat, read(rel))):
            fail("stale", msg)


def check_ledger():
    if not os.path.exists(os.path.join(ROOT, "docs/final-round.md")):
        fail("ledger", "docs/final-round.md does not exist")
        return
    if not os.path.exists(LEDGER):
        if os.environ.get("LCO_LEDGER_SKIP") == "1" or os.environ.get("LCO_ALLOW_NO_LEDGER") == "1":
            print(f"ledger: skipped on request (LCO_LEDGER_SKIP=1; LEDGER.json not found at {LEDGER})")
            return
        fail("ledger", f"LEDGER.json not found at {LEDGER}: set LCO_LEDGER to it, or LCO_LEDGER_SKIP=1 to skip this check on purpose")
        return
    data = json.load(open(LEDGER))
    # the fate table covers the phase 3 reviews (r3 to r18 and the unnumbered ids); r19 and later
    # review the hardening pass itself and are answered by the later rounds
    ids = [e["id"] for e in data["tracked"] + data["low_untracked"]
           if not re.match(r"r(\d+)-", e["id"]) or int(re.match(r"r(\d+)-", e["id"]).group(1)) < 19]
    text = read("docs/final-round.md")
    missing = [i for i in ids if not re.search(r"^\| " + re.escape(i) + r" \|", text, flags=re.M)]
    if missing:
        fail("ledger", f"final-round.md has no row for {len(missing)} ledger ids, first: {missing[:5]}")


# the two extension records get their rows in the later hardening rounds; --strict (the merged tree) requires them
LATE_AREAS = ("ext-run", "ext-data")
OUTCOME = r"(?:fixed|fixed-doc|already-fixed|wrong|deferred|not-done|partial|partly)\b"


def check_fates():
    """A fate cell 'see docs/hardening/X.md' is only a pointer: the id must have an outcome row there."""
    pending = set()
    late = []
    for line in read("docs/final-round.md").splitlines():
        m = re.search(r"see docs/hardening/([\w-]+)\.md", line)
        if not m or not line.startswith("| "):
            continue
        rid, area = line.split("|")[1].strip(), m.group(1)
        rec = f"docs/hardening/{area}.md"
        if not os.path.exists(os.path.join(ROOT, rec)):
            if area == "docs" or STRICT:
                fail("fates", f"{rec} does not exist (final-round points {rid} to it)")
            pending.add(area)
            continue
        # the first cell may name several ids ("| r3-RT-1, r6-ST-7 | fixed |")
        # the outcome row may be in the round 1 record or in the round 2 record of the area (r2-<area>.md)
        # (the ext-run / ext-data split came after the fate table: a row of one may sit in the other)
        names = [area] + [a for a in ("ext-run", "ext-data") if area in ("ext-run", "ext-data") and a != area]
        text = ""
        for a in names:
            for f in (f"docs/hardening/{a}.md", f"docs/hardening/r2-{a}.md"):
                if os.path.exists(os.path.join(ROOT, f)):
                    text += read(f)
        if not re.search(r"^\| (?:[^|]*, )?" + re.escape(rid) + r"(?: \([^)]*\))?(?:,[^|]*)? \| " + OUTCOME, text, flags=re.M):
            if area in LATE_AREAS and not STRICT:
                late.append(rid)
            else:
                fail("fates", f"final-round points {rid} to {rec}, which has no outcome row for it")
    if late:
        print(f"fates: {len(late)} pointers into ext-run.md / ext-data.md have no row yet (their areas write them in the hardening rounds; --strict fails on them)")
    if pending:
        print(f"fates: records of {sorted(pending)} are not in this branch; their pointers are checked after the merge")


PATH_ROOTS = ("scripts/", "themes/", "tests/", "crates/", "docs/", "contracts/", "vendor/")


def check_frozen():
    """The contracts are drafts that are additive-only inside major 1 (r19-PF-14). 'frozen' is allowed for
    animation ('frozen animation' in a golden) and for a negation ('not frozen'); the records are exempt."""
    for rel in md_files() + ["themes/lco/api.slint"]:
        if rel.startswith(("docs/hardening/", "research/")) or rel == "docs/final-round.md":
            continue
        for n, line in enumerate(read(rel).splitlines(), 1):
            if re.search(r"\bfrozen\b", line, re.I) and not re.search(r"frozen animation|not frozen|not .{0,20}frozen|frozen clock", line, re.I):
                msg = f"{rel}:{n}: says 'frozen' (write: draft, additive-only inside major 1)"
                if STRICT:
                    fail("frozen", msg)
                else:
                    print("frozen (reworded by its area before the merge):", msg)


def check_rounds():
    """An id with another outcome in docs.md (round 1) than in r2-docs.md (round 2) says so in its docs.md row."""
    def rows(rel):
        d = {}
        for line in read(rel).splitlines():
            m = re.match(r"\| ([^|]+) \| ([^|]+) \|", line)
            if m:
                for i in m.group(1).split(","):
                    d[i.strip()] = (m.group(2).strip(), line)
        return d
    r1, r2 = rows("docs/hardening/docs.md"), rows("docs/hardening/r2-docs.md")
    n = 0
    for i, (o1, line) in r1.items():
        if i in r2 and r2[i][0] != o1:
            n += 1
            if "r2-docs.md" not in line:
                fail("rounds", f"docs.md says {i} is {o1}, r2-docs.md says {r2[i][0]}, and the docs.md row has no round 2 note")
    if n < 5:
        fail("rounds", f"only {n} ids differ between docs.md and r2-docs.md; the rule looks at the wrong rows")


def check_paths():
    """Backticked repo paths exist, unless the line says the file is planned or not written."""
    for rel in ("README.md", "docs/manual.md", "docs/building.md", "PLAN.md", "docs/phase3-spec.md", "contracts/README.md"):
        if read(rel).startswith("> Historical"):
            continue
        for n, line in enumerate(read(rel).splitlines(), 1):
            if re.search(r"planned|not written|not in the tree|does not exist|do not exist|not exist", line):
                continue
            for m in re.finditer(r"`([^`\s]+)`", line):
                p = re.sub(r":\d+(-\d+)?$", "", m.group(1).rstrip(".,:;"))
                if not p.startswith(PATH_ROOTS) or re.search(r"[*<>{}$|]", p) or p.endswith("/..."):
                    continue
                if not os.path.exists(os.path.join(ROOT, p.split("::")[0])):
                    fail("paths", f"{rel}:{n}: `{p}` does not exist")


def check_tests():
    """Test names in the hardening records must still exist (renamed tests were left in core.md)."""
    text = []
    for base, dirs, files in os.walk(ROOT):
        dirs[:] = [d for d in dirs if d not in ("target", ".git", ".worktrees", "node_modules", "docs", "vendor")]
        for f in files:
            if f.endswith((".rs", ".sh", ".py", ".mk", ".toml", ".slint", ".js")) or f == "Makefile":
                try:
                    with open(os.path.join(base, f), encoding="utf-8") as fh:
                        text.append(fh.read())
                except (OSError, UnicodeDecodeError):
                    pass
    code = "\n".join(text)
    names = set(re.findall(r"[a-z0-9_]+", code))
    d = os.path.join(ROOT, "docs/hardening")
    # every record in docs/hardening is checked (CL2-7: the pass 1 records named tests that no longer exist);
    # a name that was removed on purpose is written inside ~~ ~~ (strike-through)
    recs = sorted(x for x in os.listdir(d) if x.endswith(".md")) if os.path.isdir(d) else []
    for f in recs:
        if not os.path.exists(os.path.join(d, f)):
            continue
        # a record that says it is historical (the Hub host and its tests were deleted 2026-12-19) names tests that are gone
        if read(f"docs/hardening/{f}").startswith("> Historical"):
            continue
        for n, line in enumerate(read(f"docs/hardening/{f}").splitlines(), 1):
            for m in re.finditer(r"(?<!~~)`([^`]+)`(\.\.\.)?(?!~~)", line):
                for name in re.finditer(r"(?<![A-Za-z0-9_.-])[a-z][a-z0-9]*(?:_[a-z0-9]+){3,}_?(\.\.\.)?", m.group(1) + (m.group(2) or "")):
                    t = name.group(0)
                    prefix = t.endswith("_") or t.endswith("...")
                    t = t.rstrip(".").rstrip("_") if prefix else t
                    if prefix:
                        ok = t in code
                    else:
                        ok = t in names
                    if not ok:
                        fail("tests", f"docs/hardening/{f}:{n}: `{t}` is not in the code")
            # a bare name after a file name in a row ("app.rs the_name"), the way the area records cite their tests
            for m in re.finditer(r"(?<!~~)\b[a-z0-9_-]+\.(?:rs|sh|py)\s+([a-z][a-z0-9]*(?:_[a-z0-9]+){3,})\b(?!~~)", line):
                if m.group(1) not in names:
                    fail("tests", f"docs/hardening/{f}:{n}: {m.group(1)} is not in the code")


def _minutes(txt):
    """'13 hours 46 minutes' or '5 h 45 min' -> minutes."""
    m = re.search(r"(\d+)\s*(?:hours?|h)\b(?:\s*(\d+)\s*(?:minutes?|min))?", txt)
    if m:
        return int(m.group(1)) * 60 + int(m.group(2) or 0)
    m = re.search(r"(\d+)\s*(?:minutes?|min)\b", txt)
    return int(m.group(1)) if m else None


def final_round_problems(text):
    """Problems of docs/final-round.md: an id used twice in the Q, T or S rows, and times that do not add up (CL2-8:
    the stated total of the live tests was 46 minutes off and Q-40 was used for two questions)."""
    out = []
    for kind in "QTS":
        seen = {}
        for m in re.finditer(r"^\| (%s-\d+) \|" % kind, text, re.M):
            seen[m.group(1)] = seen.get(m.group(1), 0) + 1
        out += [f"{i} is the id of {n} rows" for i, n in seen.items() if n > 1]
    mins = {}
    for line in text.splitlines():
        m = re.match(r"\|\s*([TS]-\d+)\s*\|", line)
        if m:
            cells = [c.strip() for c in line.strip().strip("|").split("|")]
            t = [c for c in cells if re.fullmatch(r"\d+ min", c)]
            if not t:
                out.append(f"{m.group(1)} has no 'N min' cell")
            else:
                mins[m.group(1)] = int(t[-1].split()[0])
    if not mins:
        return out + ["no T or S rows with a time were found"]
    tt = sum(v for k, v in mins.items() if k[0] == "T")
    ss = sum(v for k, v in mins.items() if k[0] == "S")
    m = re.search(r"\*\*Total: about ([^(]*)\((\d+) minutes[^:]*: (\d+) for the T rows and (\d+) for the S rows\)", text)
    if not m:
        out.append("the 'Total: about ... (N minutes ...: A for the T rows and B for the S rows)' sentence was not found")
    else:
        stated = (_minutes(m.group(1)), int(m.group(2)), int(m.group(3)), int(m.group(4)))
        if stated != (tt + ss, tt + ss, tt, ss):
            out.append(f"stated total {stated} but the Time column adds up to {tt + ss} minutes ({tt} for T, {ss} for S)")
    total_in_sittings = 0
    for line in text.splitlines():
        m = re.match(r"\| \*\*(\d[ab]?)\. [^|]*\|([^|]*)\|([^|]*)\|", line)
        if not m:
            continue
        rows = m.group(2)
        ids = set(re.findall(r"[TS]-\d+", rows))
        for a, b in re.findall(r"(S-\d+) to (S-\d+)", rows):
            lo, hi = int(a[2:]), int(b[2:])
            ids |= {f"S-{n}" for n in range(lo, hi + 1)}
        got = sum(mins.get(i, 0) for i in ids)
        want = _minutes(m.group(3))
        total_in_sittings += got
        if want != got:
            out.append(f"sitting {m.group(1)} is stated as {want} minutes but its rows add up to {got}")
    if total_in_sittings and total_in_sittings != tt + ss:
        out.append(f"the sittings hold {total_in_sittings} minutes of rows, all rows have {tt + ss}")
    return out


def check_final_round():
    for p in final_round_problems(read("docs/final-round.md")):
        fail("finalround", p)


def outcome_conflicts(rows_by_file):
    """An id that is open in one round 2 record and closed in another, where the open row does not say 'see <file>'.
    rows_by_file: {file: [(id, outcome)]}."""
    open_k = ("not-done", "open", "partial", "handed")
    closed_k = ("fixed", "fixed-doc", "already-fixed", "wrong")
    seen = {}
    for f, rows in rows_by_file.items():
        for i, o in rows:
            seen.setdefault(i, []).append((f, o))
    out = []
    for i, v in seen.items():
        def kind(o):
            if o.startswith("see "):
                return "see"
            if re.match(r"fixed \(part", o):
                return None
            k = re.split(r"[ (:]", o.strip("*` "))[0]
            return "open" if k in open_k else "closed" if k in closed_k else None
        kinds = [(f, o, kind(o)) for f, o in v]
        if any(k == "open" for _, _, k in kinds) and any(k == "closed" for _, _, k in kinds):
            for f, o, k in kinds:
                if k == "open":
                    out.append(f"{i} is '{o[:30]}' in {f} but closed in another record; the open row must say 'see <file>'")
    return out


def check_outcomes():
    d = os.path.join(ROOT, "docs/hardening")
    rows = {}
    for f in sorted(os.listdir(d)) if os.path.isdir(d) else []:
        if f.startswith("r2-") and f.endswith(".md") and f != "r2-README.md":
            rows[f] = []
            for line in read(f"docs/hardening/{f}").splitlines():
                m = re.match(r"\| ([^|]+) \| ([^|]+) \|", line)
                if m:
                    for i in m.group(1).split(","):
                        i = i.strip()
                        if re.fullmatch(r"[A-Za-z0-9]+(?:-[A-Za-z0-9]+)+", i):
                            rows[f].append((i, m.group(2).strip()))
    for p in outcome_conflicts(rows):
        fail("outcomes", p)


KINDS = r"text|number|duration|date|tier|chip|list|rating|progress|url|bool"


def check_kinds():
    """The field kinds of the spec table (5.2) are the ones docs/extensions/reference.md section 4 lists (r19-SR-7)."""
    ref = read("docs/extensions/reference.md")
    para = re.search(r"Core ids (?:and their kinds|with their kind[^:]*):(.*?)Yours:", ref, flags=re.S)
    if not para:
        fail("kinds", "reference.md: 'Core ids and their kinds' paragraph not found")
        return
    ref_kind, pending = {}, []
    body = re.sub(r"\(group `\w+`\)", "", para.group(1))
    for m in re.finditer(r"`(\w+)`|\b(" + KINDS + r")\b", body):
        if m.group(1):
            pending.append(m.group(1))
        else:
            for i in pending:
                ref_kind[i] = m.group(2)
            pending = []
    spec = read("docs/phase3-spec.md")
    seen = 0
    for line in spec.splitlines():
        cells = [c.strip() for c in line.split("|")]
        if len(cells) < 6 or not cells[1].startswith("`") or cells[1].startswith("`x."):
            continue
        kind = re.match(r"(\w+)", cells[2])
        ids = re.findall(r"`(\w+)`", cells[1])
        if not kind or kind.group(1) not in KINDS.split("|") or not ids:
            continue
        for i in ids:
            if i not in ref_kind:
                continue
            seen += 1
            if ref_kind[i] != kind.group(1):
                fail("kinds", f"phase3-spec 5.2 says {i} is {kind.group(1)}; reference.md says {ref_kind[i]}")
    if seen < 10:
        fail("kinds", f"only {seen} field rows compared; the table or the paragraph changed shape")


def check_fixeddoc():
    """A fate 'fixed-doc' needs an outcome row in the record of its area (when the record is in the tree)."""
    for line in read("docs/final-round.md").splitlines():
        c = [x.strip() for x in line.split("|")]
        if not line.startswith("| ") or len(c) < 8 or not c[6].startswith("fixed-doc"):
            continue
        rid, area = c[1], c[3]
        rec = f"docs/hardening/{area}.md"
        if not os.path.exists(os.path.join(ROOT, rec)):
            fail("fixeddoc", f"{rid}: fixed-doc, but the record {rec} of its area is not in the tree")
            continue
        # the outcome row may be in the round 1 record or in the round 2 record of the area (r2-<area>.md)
        # (the ext-run / ext-data split came after the fate table: a row of one may sit in the other)
        names = [area] + [a for a in ("ext-run", "ext-data") if area in ("ext-run", "ext-data") and a != area]
        text = ""
        for a in names:
            for f in (f"docs/hardening/{a}.md", f"docs/hardening/r2-{a}.md"):
                if os.path.exists(os.path.join(ROOT, f)):
                    text += read(f)
        if not re.search(r"^\| (?:[^|]*, )?" + re.escape(rid) + r"(?: \([^)]*\))?(?:,[^|]*)? \| " + OUTCOME, text, flags=re.M):
            fail("fixeddoc", f"{rid}: fixed-doc, but {rec} has no outcome row for it")


STOP = set("""about above after again against always another around before behind being below between check could does doing during
every first found from further games going have having into later maybe might never other should still than their there these
those through under until using which while whole with within without would your yours where when what will""".split())


def phase_rows():
    """(phase numbers, 'what I need from you' cell) of the phase table of PLAN.md."""
    out = []
    for line in read("PLAN.md").splitlines():
        m = re.match(r"\| (?:\*\*)?(\d+[a-c]?(?:, \d+)?)(?:\*\*)? \|", line)
        c = [x.strip() for x in line.split("|")]
        if m and len(c) >= 7:
            out.append((re.findall(r"\d+", m.group(1)), c[-2]))
    return out


def check_asks():
    """Every sentence the user is asked in a phase row has its words in the final-round rows of that phase (r19-PF-7)."""
    fr = read("docs/final-round.md")
    top = fr.split("## 4. Before the round")[0]
    rows = [l for l in top.splitlines() if l.startswith("| Q-") or l.startswith("| T-") or l.startswith("| ")]
    rows = [l for l in rows if re.match(r"\| (Q|T)-\d+ ", l)]
    rows += [l for l in top.splitlines() if l.startswith("| ") and not re.match(r"\| (Q|T)-\d+ ", l) and "Phase" not in l.split("|")[1]]
    n = 0
    for phases, cell in phase_rows():
        if phases == ["15"]:
            continue
        mine = []
        for l in rows:
            cells = [x.strip() for x in l.split("|")]
            col = cells[2] if re.match(r"\| (Q|T)-", l) else (cells[2] if len(cells) > 2 else "")
            if any(p in re.findall(r"\d+", col) for p in phases) or (not re.match(r"\| (Q|T)-", l) and any(p in re.findall(r"\d+", cells[2]) for p in phases)):
                mine.append(l.lower())
        blob = " ".join(mine)
        for sent in re.split(r"(?<=[.?!])\s+|;\s+", re.sub(r"\*\*|`|\([^)]*\)", "", cell)):
            words = {w for w in re.findall(r"[a-z]{6,}", sent.lower()) if w not in STOP}
            if len(words) < 2:
                continue
            n += 1
            got = {w for w in words if re.search(r"\b" + re.escape(w[:6]), blob)}
            if len(got) * 2 < len(words):
                fail("asks", f"PLAN phase {'/'.join(phases)} asks \"{sent.strip()[:70]}\" but docs/final-round.md sections 1 to 3 do not cover it (missing {sorted(words - got)[:4]})")
    if n < 20:
        fail("asks", f"only {n} sentences compared; PLAN's phase table changed shape")


def check_programfiles():
    """protocol.md lists the same source-file endings as discover.rs is_program_file (r2b-ext-1-9)."""
    rs = os.path.join(ROOT, "crates/lco-ext/src/discover.rs")
    if not os.path.exists(rs):
        return
    code = open(rs, encoding="utf-8").read()
    m = re.search(r"pub fn is_program_file.*?matches!\((.*?)\n    \)", code, re.S)
    if not m:
        fail("programfiles", "discover.rs is_program_file not found")
        return
    exts = set(re.findall(r'"([a-z]+)"', m.group(1)))
    doc = read("docs/extensions/protocol.md")
    for e in sorted(exts):
        if not re.search(r"\." + e + r"\b", doc):
            fail("programfiles", f"protocol.md does not list .{e}, which discover.rs counts as a source file")


def vendored():
    """{(name, version): (folder, licence)} of the crates in vendor/."""
    out = {}
    for top in ("vendor", "vendor/slint"):
        d = os.path.join(ROOT, top)
        for name in sorted(os.listdir(d)) if os.path.isdir(d) else []:
            if os.path.exists(os.path.join(d, name, "Cargo.toml")):
                p = tomllib.loads(read(f"{top}/{name}/Cargo.toml"))["package"]
                out[(p["name"], p["version"])] = (f"{top}/{name}", p["license"])
    return out


def has_licence(folder):
    """Whether a licence file lies in the folder of a crate (Slint's are in LICENSES/)."""
    names = [n for d in (folder, f"{folder}/LICENSES") if os.path.isdir(os.path.join(ROOT, d))
             for n in os.listdir(os.path.join(ROOT, d)) if os.path.isfile(os.path.join(ROOT, d, n))]
    return any(re.match(r"(UN)?LICEN[SC]E|COPYING|GPL-3\.0-only", n) for n in names)


def check_vendor(table, notes, built):
    """The table "In `vendor/`" and the folder are the same crates, built from there, with their licences."""
    again, have = "run scripts/third-party-crates.py", vendored()
    rows = {(n, v): (licence, source, changed) for n, v, licence, source, changed, _ in re.findall(
        r"^\| ([^|]+) \| ([^|]+) \| ([^|]*) \| ([^|]*) \| ([^|]+) \| (yes|no) \|$", table, re.M)}
    for n, v in sorted(set(rows) - set(have)):
        fail("crates", f"docs/third-party-crates.md lists {n} {v} in vendor/, where it is not ({again})")
    for (n, v), (folder, licence) in sorted(have.items()):
        if (n, v) not in rows:
            fail("crates", f"{n} {v} of {folder} is not in the vendor/ table of docs/third-party-crates.md ({again})")
        elif rows[(n, v)][0] != licence or not re.match(r"https?://", rows[(n, v)][1]):
            fail("crates", f"{n} {v} of {folder} is {licence}; docs/third-party-crates.md says {rows[(n, v)][:2]} ({again})")
        for patch in re.findall(r"`(vendor/[^`]+)`", rows.get((n, v), ("", "", ""))[2]):
            if not os.path.exists(os.path.join(ROOT, patch)):
                fail("crates", f"{n} {v} is changed by {patch}, which does not exist")
        if (n, v) not in built:
            fail("crates", f"{n} {v} lies in {folder}, but Cargo.lock does not take it from there")
        if not has_licence(folder):
            fail("crates", f"{folder} has no licence file")
        if not re.search(rf"(?<![\w-]){re.escape(n)}(?![\w-])", notes):
            fail("crates", f"docs/third-party.md does not name {n}, which lies in {folder}")


def check_crates():
    """docs/third-party-crates.md and Cargo.lock list the same packages (p6a-rv-safety-10)."""
    if not os.path.exists(os.path.join(ROOT, "Cargo.lock")):
        return
    lock, here = set(), set()
    for block in read("Cargo.lock").split("[[package]]")[1:]:
        nv = (re.search(r'^name = "(.+)"', block, re.M)[1], re.search(r'^version = "(.+)"', block, re.M)[1])
        (lock if re.search(r'^source = "', block, re.M) else here).add(nv)
    doc, notes = read("docs/third-party-crates.md"), read("docs/third-party.md")
    table, _, rest = doc.partition("## Not in the program")
    table, _, vendor = table.partition("## In `vendor/`")
    check_vendor(vendor, notes, here)
    rows = [r for r in re.findall(r"^\| ([^|]+) \| ([^|]+) \| ([^|]*) \| ([^|]*) \|$", table, re.M) if r[0] not in ("Crate",)]
    listed = {(n, v) for n, v, _, _ in rows}
    other = {tuple(m.rsplit("@", 1)) for m in re.findall(r"`([^`@\s]+@[^`\s]+)`", rest)}
    again = "run scripts/third-party-crates.py"
    for n, v in sorted(lock - listed - other):
        fail("crates", f"{n} {v} of Cargo.lock is not in docs/third-party-crates.md ({again})")
    for n, v in sorted((listed | other) - lock):
        fail("crates", f"docs/third-party-crates.md lists {n} {v}, which is not in Cargo.lock ({again})")
    for n, v in sorted(listed & other):
        fail("crates", f"docs/third-party-crates.md lists {n} {v} as linked and as not linked ({again})")
    for n, v, licence, source in rows:
        if not licence.strip() or not re.match(r"https?://", source):
            fail("crates", f"{n} {v} has no licence or no source in docs/third-party-crates.md")
        if "MPL" in licence and " OR " not in licence and source not in notes:
            fail("crates", f"{n} {v} is under {licence}: docs/third-party.md must say where its source is ({source})")
    if re.search(r"phase 15", notes):
        fail("crates", "docs/third-party.md sends the reader to phase 15, which was dropped")


for check in (check_links, check_config, check_padevent, check_guide_version, check_selftest, check_stale, check_ledger, check_fates, check_rounds, check_frozen, check_paths,
              check_tests, check_programfiles, check_kinds, check_fixeddoc, check_asks, check_crates, check_final_round, check_outcomes):
    try:
        check()
    except Exception as e:  # a missing file is a failed check, not a crash
        fail(check.__name__, f"{type(e).__name__}: {e}")

if fails:
    print("\n".join(fails))
    print(f"check-docs: {len(fails)} problem(s)")
    sys.exit(1)
print("check-docs: ok")
