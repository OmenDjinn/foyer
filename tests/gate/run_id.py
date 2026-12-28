#!/usr/bin/env python3
"""tests/run-id.sh: run test ids of the phase 4 spec by the runner table of spec 10.7.

    tests/run-id.sh <place> <id>...     place: a crate (lco-base, lco-core, ...), `helper` or `script`
    tests/run-id.sh --id <id>...        the place is read from tests/gate/owners.txt
    tests/run-id.sh --merge <name>      every row of tests/gate/owners.txt for <name> and the merges before it (12.1)

In a run for a merge (--merge, or LCO_GATE_MERGE, which `make check-partial` sets), the prefix ids
golden_negative_control_* and golden_negative_control_real_* leave out a member whose state is `control_pending` for
a later merge (`ui-confirm` names ui); from that merge on it runs, and a SKIP line of the harness for it fails it.

A test matches an id only by its last path segment, exactly (`<id>` or `<path>::<id>`); a prefix id `x_*` matches
names whose last segment starts with `x_`. Never a substring filter, never `*`.
  crate   `cargo test -p <crate> -- --list`, then `cargo test -p <crate> -- --exact <full name>...`; an #[ignore]d
          test is proved by its `... ok` line in target/gate/<step>.log of the step its tests/lint/ignore.allow
          line names, written by this gate run (check-all.sh removes old logs first): a partial gate has that log
          only when the merge's row in tests/gate/partial.txt has the step, which lint_check_partial_steps_by_merge
          checks for every merge from the id's owner on (G-50); a missing log is named in the failure
  helper  `tests/helper-test.sh -k test_<id>`: exactly one line `test_<id> (<module>.<class>.test_<id>) ... ok`
  script  the id's own command (lint scripts, gate self-tests, e2e scripts, golden harness, bench, install-test,
          integration scripts; an e2e id of docs/phase6a-spec.md runs tests/e2e/phase6a.sh <id>); its output must have the line `PASS <id>` (golden: `PASS golden:<state> <theme>`
          for each theme of the state) and no `FAIL <id>`, and the command must pass by the rule of spec 10.6:
          exit 0, and for it_* the last line `PASS <id>` (rule "last"); exit 0 for a command that proves only
          this id (rule "rc": a one-id lint script, a gate self-test, phase4.sh <id>, bench.sh <id>, the golden
          harness, install-test.sh); a script that prints the lines of several ids (rule "line": no_ignore.sh,
          ids_selftest.sh, partial_steps.sh, helper_guard.sh) passes an id by its own PASS line and no FAIL line,
          whatever it exits, since its exit belongs to all its ids
Exit: 0 every id passed; 2 cargo or the runner ran and an id matched no test (nothing failed); 1 a test failed or
cargo itself failed (no `test result` line: "cargo failed"), or the helper suite failed to run (helper-test.sh
printed `helper-test: FAIL:`, a test module could not be imported, or no `Ran N tests` line); 75 a bench was not
measured (machine busy, section 9) and every other id passed (1 and 2 win over 75).
JOBS (default 3) is passed to cargo as -j. Logs of each command go to target/gate/run-id/.
LCO_RUN_ID_STANDINS=<dir> (the gate's self-tests only): a script command whose file name is in <dir> runs that file
instead (stand-ins for cats-restore.sh, write_sites.sh, ...). LCO_RUN_ID_GATE_LOGS=<dir> (self-tests
only): the step logs of an ignored test are read from <dir> instead of target/gate.
"""

import os
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tests" / "lint"))
import ids as idsmod  # noqa: E402

# phase 4's merges (12.1), then phase perf's (docs/phaseperf-spec.md section 8), then the five of phase 6a
# (docs/phase6a-spec.md section 8: the four looks, the host last); a phase 6a merge has no partial gate
# (tests/gate/partial.txt is phase 4's), its part's suite is in its spec section
ORDER = ["gate", "base", "themekit", "lutris", "data", "rules", "ext", "theme-base", "ui", "e2e",
         "perf-bench", "perf-grids", "perf-views", "perf-covers",
         "handheld", "orbit", "flow", "blades", "host"]
LOGDIR = ROOT / "target" / "gate" / "run-id"
JOBS = os.environ.get("JOBS", "3")
CARGO = ["nice", "-n", "15", "cargo"]
# spec 10.7 "Which script prints which PASS <id> line", plus lint_api_sigs_match (decision G-10)
LINT_SCRIPTS = {
    "lint_write_sites": "write_sites.sh", "lint_no_sql_format": "no_sql_format.sh", "lint_test_ids": "test_ids.py",
    "lint_test_ids_fails_on_undefined": "ids_selftest.sh", "lint_ids_reads_section_10": "ids_selftest.sh",
    "lint_ids_ran_fails_on_missing": "ids_selftest.sh", "lint_ids_prefix_and_optionb": "ids_selftest.sh",
    "lint_ids_expands_negative_controls": "ids_selftest.sh", "lint_no_ignore": "no_ignore.sh",
    "lint_no_ignore_fails_on_ignore": "no_ignore.sh", "lint_e2e_no_sleep": "no_sleep.sh",
    "lint_no_discover_in_tests": "no_discover_in_tests.sh", "lint_ui_no_db": "ui_no_db.sh",
    "lint_one_witness": "one_witness.sh", "lint_state_open_callers": "state_open_callers.sh",
    "lint_helper_guard_import": "helper_guard.sh", "lint_docs_phase4": "docs_phase4.py",
    "lint_invoke_on_args": "invoke_on.sh", "lint_check_partial_steps_by_merge": "partial_steps.sh",
    "lint_check_partial_runs_without_ids": "partial_steps.sh", "lint_api_sigs_match": "api_sigs.sh",
}
GATE_SELFTESTS = idsmod.GATE_SELFTESTS
IT_SCRIPTS = {"it_cats_restore_cli": ["tests/integration-core/cats-restore.sh"],
              "it_identity_real_lutris": ["tests/integration-core/identity-real-lutris.sh", "basic"],
              "it_identity_real_lutris_rename": ["tests/integration-core/identity-real-lutris.sh", "rename"]}


class Result:
    def __init__(self):
        self.ok, self.fail, self.zero, self.busy = [], [], [], []

    def exit_code(self):
        # a bench that was not measured hides no other result: 75 only when every other id passed
        if self.fail:
            return 1
        if self.zero:
            return 2
        return 75 if self.busy else 0


def last(name):
    return name.rsplit("::", 1)[-1]


def matches(name, tok):
    seg = last(name)
    return seg.startswith(tok[:-1]) if tok.endswith("*") else seg == tok


def run(cmd, logname, env=None):
    LOGDIR.mkdir(parents=True, exist_ok=True)
    log = LOGDIR / logname
    print(f"run-id: {' '.join(cmd)}  (log {log.relative_to(ROOT)})", flush=True)
    p = subprocess.run(cmd, cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                       env=dict(os.environ, **(env or {})))
    log.write_text(p.stdout)
    return p.returncode, p.stdout.splitlines()


def ignore_steps(name):
    """The steps the ignore.allow line of a test fn names (`step=<name>`)."""
    steps = []
    p = ROOT / "tests" / "lint" / "ignore.allow"
    if p.exists():
        for line in p.read_text().splitlines():
            cols = [c.strip() for c in line.split(" | ")]
            if len(cols) == 4 and cols[1] == last(name):
                steps += re.findall(r"step=([a-z0-9-]+)", cols[2])
    return steps


def run_crate(crate, toks, res):
    rc, out = run(CARGO + ["test", "-j", JOBS, "-p", crate, "--", "--list"], f"{crate}.list.log")
    if rc != 0:
        print(f"run-id: cargo failed (cargo test -p {crate} -- --list exited {rc}; no test list)")
        res.fail += [f"{t}: cargo failed" for t in toks]
        return
    names = [line[:-len(": test")] for line in out if line.endswith(": test")]
    want = {}
    for t in toks:
        hit = sorted({n for n in names if matches(n, t)})
        if hit:
            want[t] = hit
        else:
            print(f"run-id: no test matched {t} in {crate}")
            res.zero.append(t)
    if not want:
        return
    full = sorted({n for h in want.values() for n in h})
    rc, out = run(CARGO + ["test", "-j", JOBS, "--no-fail-fast", "-p", crate, "--", "--exact", *full],
                  f"{crate}.run.log")
    if not any(line.startswith("test result:") for line in out):
        print(f"run-id: cargo failed (cargo test -p {crate} exited {rc} with no `test result` line)")
        res.fail += [f"{t}: cargo failed" for t in want]
        return
    status = {}
    for line in out:
        m = idsmod.CARGO_LINE.match(line)
        if m:
            status.setdefault(m.group(1), set()).add(m.group(2))
    for t, hit in want.items():
        bad = []
        for n in hit:
            s = status.get(n, set())
            if s == {"ok"}:
                print(f"test {n} ... ok")
            elif s == {"ignored"}:
                steps = ignore_steps(n)
                proved, missing = False, []
                logs = pathlib.Path(os.environ.get("LCO_RUN_ID_GATE_LOGS") or ROOT / "target" / "gate")
                shown = logs.relative_to(ROOT) if logs.is_relative_to(ROOT) else logs
                for step in steps:
                    log = logs / f"{step}.log"
                    if not log.exists():
                        missing.append(step)
                    elif any((m := idsmod.CARGO_LINE.match(line)) and last(m.group(1)) == last(n)
                             and m.group(2) == "ok" for line in log.read_text(errors="replace").splitlines()):
                        print(f"test {n} ... ok (ignored here; ok in {shown}/{step}.log)")
                        proved = True
                        break
                if not proved:
                    why = f"{n} is ignored and has no ok line in the log of its step ({', '.join(steps) or 'no step=<name> in tests/lint/ignore.allow'})"
                    if missing:
                        why += (f"; {', '.join(f'{shown}/{s}.log' for s in missing)} does not exist: this run did not run "
                                f"{'that step' if len(missing) == 1 else 'those steps'} (a partial gate runs a step only "
                                f"when the merge's row in tests/gate/partial.txt has it)")
                    bad.append(why)
            else:
                bad.append(f"{n}: {', '.join(sorted(s)) or 'no result line'}")
        if bad:
            res.fail.append(f"{t}: " + "; ".join(bad))
        else:
            res.ok.append(t)


def run_helper(toks, res):
    cmd = ["tests/helper-test.sh"]
    for t in toks:
        cmd += ["-k", "test_" + t.rstrip("*")]
    rc, out = run(cmd, "helper.log")
    if any("no helper yet, skipped" in line for line in out):
        for t in toks:
            print(f"run-id: no test matched {t} (no helper yet)")
        res.zero += toks
        return
    if rc not in (0, 1, 5):
        print(f"run-id: the helper suite failed to run (exit {rc}); see {LOGDIR / 'helper.log'}")
        res.fail += [f"{t}: helper runner failed (exit {rc})" for t in toks]
        return
    # exit 1 is also helper-test.sh's own failure (no suite, the fixture build, ~/.config/lutris appeared) and a suite
    # that cannot load: that is a broken run, not a typo (exit 2 is only for a run that happened and matched nothing)
    broken = [line for line in out if line.startswith("helper-test: FAIL:") or "unittest.loader._FailedTest" in line]
    if broken or not any(re.match(r"^Ran \d+ tests? in ", line) for line in out):
        why = broken[0].strip() if broken else "no `Ran N tests` line"
        print(f"run-id: the helper suite failed to run ({why}); see {LOGDIR / 'helper.log'}")
        res.fail += [f"{t}: helper suite failed to run ({why})" for t in toks]
        return
    lines = []
    for line in out:
        m = idsmod.HELPER_LINE.match(line)
        if m and m.group(2).endswith("." + m.group(1)):
            lines.append((m.group(1), m.group(3)))
    for t in toks:
        want = "test_" + t.rstrip("*")
        hit = [(n, s) for n, s in lines if (n.startswith(want) if t.endswith("*") else n == want)]
        if not hit:
            print(f"run-id: no test matched {t} in helper/tests")
            res.zero.append(t)
        elif any(s != "ok" for _n, s in hit):
            res.fail.append(f"{t}: " + ", ".join(f"{n} {s}" for n, s in hit if s != "ok"))
        elif not t.endswith("*") and len(hit) != 1:
            res.fail.append(f"{t}: {len(hit)} lines for {want}, want exactly one")
        else:
            res.ok.append(t)


_IDS = []


def ids_obj():
    """The ids of this tree (tests/lint/ids.py), built once; LCO_RUN_ID_STATES replaces the mock state files."""
    if not _IDS:
        argv = []
        for f in filter(None, os.environ.get("LCO_RUN_ID_STATES", "").split(":")):
            argv += ["--states", f]
        _IDS.append(idsmod.Ids(idsmod.main_args(argv)))
    return _IDS[0]


CURRENT = []   # the merge this run is for: --merge <name>, else LCO_GATE_MERGE (set by make check-partial)


def merge_named(who):
    """The merge of 12.1 a state's `pending` or `control_pending` value names: the merge itself, or `<merge>-<part>`
    ("ui-confirm" waits for the ui merge); None when it names none."""
    if who in ORDER:
        return who
    hit = [m for m in ORDER if who.startswith(m + "-")]
    return max(hit, key=len) if hit else None


def expand_controls(tok):
    """The members of golden_negative_control_* or golden_negative_control_real_*, one per state with a `without`.
    In a run for a merge, a member whose state is `control_pending` for a later merge is left out (it runs from that
    merge on; G-44): the prefix row stands for the controls each merge unblocks."""
    ids = ids_obj()
    pre = tok[:-1]
    other = idsmod.NEG_REAL if pre == idsmod.NEG else None
    states = ids.real_states if pre == idsmod.NEG_REAL else ids.mock_states
    out = []
    for i in sorted(ids.required()):
        if not i.startswith(pre) or (other and i.startswith(other)):
            continue
        who = (states.get(i[len(pre):]) or {}).get("control_pending")
        m = merge_named(who) if who else None
        if CURRENT and m and ORDER.index(m) > ORDER.index(CURRENT[0]):
            print(f"run-id: {i} waits for the merge {m} (control_pending = \"{who}\"): not run at {CURRENT[0]}")
            continue
        out.append(i)
    return out


def lint_rule(script):
    """'rc' for a lint script that prints one id's line, 'line' for one that prints several (helper_guard.sh also
    prints helper_tests_refuse_real_home)."""
    n = sum(1 for s in LINT_SCRIPTS.values() if s == script) + (script == "helper_guard.sh")
    return "rc" if n == 1 else "line"


def script_cmds(tok):
    """[(command, proof lines, pass rule)] for a script id, or None when no runner exists for it. The rules are in the
    module doc ("last", "rc", "line")."""
    if tok in LINT_SCRIPTS:
        return [(["tests/lint/" + LINT_SCRIPTS[tok]], [f"PASS {tok}"], lint_rule(LINT_SCRIPTS[tok]))]
    if tok in GATE_SELFTESTS:
        return [(["tests/lint/gate_selftest.sh", tok], [f"PASS {tok}"], "rc")]
    if tok == idsmod.HELPER_GUARD_ID:
        return [(["tests/lint/helper_guard.sh"], [f"PASS {tok}"], "line")]
    if tok in IT_SCRIPTS:
        return [(IT_SCRIPTS[tok], [f"PASS {tok}"], "last")]
    if tok in (idsmod.NEG + "*", idsmod.NEG_REAL + "*"):
        return [c for member in expand_controls(tok) for c in script_cmds(member)]
    if tok.startswith("bench_frame_selftest_"):
        # the frame bench's self-tests (phase perf spec 5): one name of tests/lint/tools_selftest.sh each
        return [(["tests/lint/tools_selftest.sh", tok], [f"PASS {tok}"], "rc")]
    if tok.startswith("install_"):
        return [(["tests/install-test.sh"], [f"PASS {tok}"], "rc")]
    return None


def standin(cmd):
    """The command with its script replaced by the stand-in of the same name in LCO_RUN_ID_STANDINS, if any."""
    d = os.environ.get("LCO_RUN_ID_STANDINS")
    if d and (pathlib.Path(d) / pathlib.Path(cmd[0]).name).is_file():
        return [str(pathlib.Path(d) / pathlib.Path(cmd[0]).name)] + cmd[1:]
    return cmd


def run_scripts(toks, res):
    cache = {}
    for t in toks:
        cmds = script_cmds(t)
        if cmds is None:
            print(f"run-id: no runner for {t} (not a script id)")
            res.fail.append(f"{t}: no runner")
            continue
        if not cmds:
            print(f"run-id: no test matched {t} (no state row or no member)")
            res.zero.append(t)
            continue
        bad, zero, busy = [], False, False
        for cmd, proof, rule in cmds:
            if cmd is None:
                bad.append(proof)
                continue
            cmd = standin(cmd)
            if not (ROOT / cmd[0]).exists():
                print(f"run-id: no test matched {t}: {cmd[0]} does not exist")
                zero = True
                continue
            key = tuple(cmd)
            if key not in cache:
                cache[key] = run(cmd, re.sub(r"[^A-Za-z0-9_.-]+", "_", " ".join(cmd))[-120:] + ".log")
            rc, out = cache[key]
            lines = [line.rstrip() for line in out]
            filled = [line for line in lines if line.strip()]
            if rc == 75 and cmd[0].endswith("bench.sh"):
                busy = True
                continue
            for p in proof:
                name = p[5:].split()[0]
                skip = [line for line in lines if line.startswith(f"SKIP {name}") and line[5 + len(name):][:1] in ("", " ", ":")]
                if f"FAIL {p[5:]}" in lines or any(line.startswith(f"FAIL {p[5:]} ") for line in lines):
                    bad.append(f"`FAIL {p[5:]}` in the output of {' '.join(cmd)}")
                elif p not in lines and skip:
                    bad.append(f"{name} is still pending at the merge {CURRENT[0] if CURRENT else '(none given)'} "
                               f"(`{skip[0]}`): the merge that unblocks it removes the mark")
                elif p not in lines:
                    if rc == 2 and not any(line.startswith("PASS ") for line in lines):
                        zero = True
                        print(f"run-id: no test matched {t}: {' '.join(cmd)} exited 2 without a PASS line")
                    else:
                        bad.append(f"no line `{p}` in the output of {' '.join(cmd)} (exit {rc})")
                elif rule in ("rc", "last") and rc != 0:
                    bad.append(f"`{p}` printed, but {' '.join(cmd)} exited {rc} (spec 10.6: exit 0)")
                elif rule == "last" and filled[-1] != p:
                    bad.append(f"`{p}` printed, but the last line of {' '.join(cmd)} is `{filled[-1]}` (spec 10.6: "
                               f"the last line `{p}`)")
        if bad:
            res.fail.append(f"{t}: " + "; ".join(bad))
        elif busy:
            res.busy.append(t)
        elif zero:
            res.zero.append(t)
        else:
            res.ok.append(t)


def read_owners():
    rows = []
    for n, line in enumerate((ROOT / "tests" / "gate" / "owners.txt").read_text().splitlines(), 1):
        line = line.split("#", 1)[0].strip()
        if not line:
            continue
        cols = line.split()
        if len(cols) != 3 or cols[1] not in ORDER:
            sys.exit(f"tests/gate/owners.txt:{n}: want `<id> <merge> <place>`: {line}")
        rows.append(tuple(cols))
    return rows


def run_places(groups):
    res = Result()
    for place, toks in groups.items():
        if place == "helper":
            run_helper(toks, res)
        elif place == "script":
            run_scripts(toks, res)
        else:
            run_crate(place, toks, res)
    return res


def main(argv):
    if not argv or argv[0] in ("-h", "--help"):
        print(__doc__)
        return 0 if argv else 1
    groups = {}
    env_merge = os.environ.get("LCO_GATE_MERGE", "")
    if env_merge in ORDER:
        CURRENT[:] = [env_merge]
    if argv[0] == "--merge":
        if len(argv) != 2 or argv[1] not in ORDER:
            print(f"run-id: --merge takes one of {' '.join(ORDER)}")
            return 1
        CURRENT[:] = [argv[1]]
        upto = ORDER.index(argv[1])
        for tok, merge, place in read_owners():
            if ORDER.index(merge) <= upto:
                groups.setdefault(place, []).append(tok)
        print(f"run-id: {sum(map(len, groups.values()))} ids of the merges {' '.join(ORDER[:upto + 1])}")
    elif argv[0] == "--id":
        owners = {tok: place for tok, _m, place in read_owners()}
        for tok in argv[1:]:
            if tok not in owners:
                print(f"run-id: {tok} has no row in tests/gate/owners.txt")
                return 1
            groups.setdefault(owners[tok], []).append(tok)
    else:
        if len(argv) < 2:
            print("run-id: usage: tests/run-id.sh <crate|helper|script> <id>...")
            return 1
        groups[argv[0]] = argv[1:]
    res = run_places(groups)
    for t in res.ok:
        print(f"ok {t}")
    for t in res.busy:
        print(f"BUSY {t}: machine busy, not measured")
    for t in res.zero:
        print(f"NO MATCH {t}: no test matched")
    for f in res.fail:
        print(f"FAIL {f}")
    code = res.exit_code()
    print(f"run-id: {len(res.ok)} ok, {len(res.fail)} failed, {len(res.zero)} matched no test, "
          f"{len(res.busy)} not measured; exit {code}")
    return code


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
