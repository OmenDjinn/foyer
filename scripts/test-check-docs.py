#!/usr/bin/env python3
"""Self-test of check-docs.py on tiny trees: the ext-run / ext-data pointers are matched, an absent record fails
in --strict, a missing LEDGER.json fails unless LCO_LEDGER_SKIP=1, and 'frozen' fails in --strict.
Other checks of check-docs.py fail on these trees (no code, no README); only the tagged lines are looked at."""
import os
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
CHECK = os.path.join(HERE, "check-docs.py")
bad = []


def tree(files):
    d = tempfile.mkdtemp(prefix="lco-checkdocs-")
    for rel, text in files.items():
        p = os.path.join(d, rel)
        os.makedirs(os.path.dirname(p), exist_ok=True)
        open(p, "w").write(text)
    return d


def run(root, *flags, env=None):
    e = dict(os.environ, LCO_LEDGER="/nonexistent/LEDGER.json")
    e.update(env or {})
    r = subprocess.run([sys.executable, "-I", CHECK, *flags, root], capture_output=True, text=True, env=e)
    return r.stdout + r.stderr


def want(label, out, needle, present=True):
    if (needle in out) != present:
        bad.append(f"{label}: {'missing' if present else 'unexpected'} {needle!r}")
        print(f"FAIL {label}\n{out}")
    else:
        print(f"ok   {label}")


FR = "| r5-ES-1 | medium | ext-run | partly | text | see docs/hardening/ext-run.md |\n"
rec = "# record\n\n| id | outcome | what | test | commit |\n|---|---|---|---|---|\n"
a = tree({"docs/final-round.md": "Fate of every review finding\n" + FR, "docs/hardening/ext-run.md": rec})
want("ext-run pointer without a row: strict fails", run(a, "--strict"), "[fates] final-round points r5-ES-1 to docs/hardening/ext-run.md")
want("ext-run pointer without a row: area branch only notes it", run(a), "[fates] final-round points r5-ES-1", present=False)
b = tree({"docs/final-round.md": "Fate of every review finding\n" + FR, "docs/hardening/ext-run.md": rec + "| r5-ES-1 | fixed | x | t | c |\n"})
want("ext-run pointer with a row passes", run(b, "--strict"), "[fates]", present=False)
c = tree({"docs/final-round.md": "Fate of every review finding\n" + FR})
want("absent record fails in strict", run(c, "--strict"), "docs/hardening/ext-run.md does not exist")
want("missing ledger fails", run(b), "[ledger] LEDGER.json not found")
want("missing ledger passes with LCO_LEDGER_SKIP=1", run(b, env={"LCO_LEDGER_SKIP": "1"}), "[ledger] LEDGER.json not found", present=False)
d = tree({"docs/final-round.md": "x\n", "docs/extensions/protocol.md": "Status: frozen for the phase 3 build\nThe frozen animation is fine\n"})
out = run(d, "--strict")
want("frozen fails in strict", out, "[frozen] docs/extensions/protocol.md:1")
want("frozen animation is allowed", out, "protocol.md:2", present=False)
# CL-2: test names in every r2-*.md row exist (backticked, or bare after a file name); a struck-through name is allowed
t1 = tree({"docs/final-round.md": "x\n", "docs/hardening/r2-engine.md": "| r1-X-1 | fixed | x | app.rs a_test_that_was_never_written_here | c |\n", "crates/a.rs": "fn a_real_test_in_the_code() {}\n"})
want("r2 bare test name that does not exist fails", run(t1), "[tests] docs/hardening/r2-engine.md:1: a_test_that_was_never_written_here")
t2 = tree({"docs/final-round.md": "x\n", "docs/hardening/r2-api.md": "| r1-X-1 | fixed | `a_gone_test_name_was_removed` | c |\n", "crates/a.rs": "fn a_real_test_in_the_code() {}\n"})
want("r2 backticked test name that does not exist fails", run(t2), "`a_gone_test_name_was_removed` is not in the code")
t3 = tree({"docs/final-round.md": "x\n", "docs/hardening/r2-api.md": "| r1-X-1 | fixed | ~~`a_gone_test_name_was_removed`~~ and `a_real_test_in_the_code` | app.rs a_real_test_in_the_code |\n", "crates/a.rs": "fn a_real_test_in_the_code() {}\n"})
want("r2 struck-through and real names pass", run(t3), "[tests]", present=False)
# CL2-7: the pass 1 records (not only r2-*.md) are checked for test names
t4 = tree({"docs/final-round.md": "x\n", "docs/hardening/engine.md": "| r1-X-1 | fixed | `a_gone_test_name_in_a_pass_one_record` | c |\n", "crates/a.rs": "fn a_real_test_in_the_code() {}\n"})
want("a pass 1 record with a gone test name fails", run(t4), "docs/hardening/engine.md:1: `a_gone_test_name_in_a_pass_one_record`")
# CL2-8: final-round ids are unique and the time totals add up
rows = "| T-1 | 1 | do x | see y | 10 min | none |\n| T-2 | 1 | do z | see y | 20 min | none |\n| S-1 | 1 | do s | see y | 5 min | none |\n"
tot = "**Total: about 35 minutes (35 minutes added up from the Time columns of the two tables below: 30 for the T rows and 5 for the S rows), in one sitting.**\n"
good = tot + "| Sitting | Rows | Time | Setup |\n|---|---|---|---|\n| **1. All** (x) | T-1, T-2, S-1 | 35 min | none |\n" + rows
f1 = tree({"docs/final-round.md": good})
want("a final-round whose totals add up passes", run(f1), "[finalround]", present=False)
f2 = tree({"docs/final-round.md": good.replace("35 min |", "40 min |")})
want("a sitting time that does not add up fails", run(f2), "[finalround] sitting 1 is stated as 40 minutes but its rows add up to 35")
f3 = tree({"docs/final-round.md": good.replace("30 for the T rows", "40 for the T rows")})
want("a stated total that does not add up fails", run(f3), "[finalround] stated total")
f4 = tree({"docs/final-round.md": good + "| T-2 | 1 | again | see y | 20 min | none |\n"})
want("a repeated T id fails", run(f4), "[finalround] T-2 is the id of 2 rows")
f5 = tree({"docs/final-round.md": "| Q-40 | 7 | a? | d | Low |\n| Q-40 | 3 | b? | d | Low |\n" + good})
want("a repeated Q id fails", run(f5), "[finalround] Q-40 is the id of 2 rows")
# CL2-6: an id open in one r2 record and closed in another must say 'see <file>' on the open row
o1 = tree({"docs/final-round.md": "x\n", "docs/hardening/r2-core.md": "| r9-X-1 | not-done | later | | |\n", "docs/hardening/r2-tests.md": "| r9-X-1 | fixed | done | | |\n"})
want("open in one record and fixed in another fails", run(o1), "[outcomes] r9-X-1 is 'not-done' in r2-core.md")
o2 = tree({"docs/final-round.md": "x\n", "docs/hardening/r2-core.md": "| r9-X-1 | see r2-tests.md | fixed there | | |\n", "docs/hardening/r2-tests.md": "| r9-X-1 | fixed | done | | |\n"})
want("a 'see' row beside the final row passes", run(o2), "[outcomes]", present=False)
# p6a-rv-safety-10: the crates' table and Cargo.lock list the same packages, with licences and sources
REG = 'source = "registry+https://github.com/rust-lang/crates.io-index"\n'
lock = "".join(f'[[package]]\nname = "{n}"\nversion = "{v}"\n{src}\n' for n, v, src in (
    ("ours", "0.1.0", ""), ("aa", "1.0.0", REG), ("mm", "0.5.5", REG), ("tool", "2.0.0", REG)))
table = ("| Crate | Version | Licence | Source |\n|---|---|---|---|\n| aa | 1.0.0 | MIT OR Apache-2.0 | https://x.example/aa |\n"
         "| mm | 0.5.5 | MPL-2.0 | https://x.example/mm |\n\n## Not in the program\n\n`tool@2.0.0`.\n")
notes = "The source of mm: https://x.example/mm\n"
good = {"docs/final-round.md": "x\n", "Cargo.lock": lock, "docs/third-party-crates.md": table, "docs/third-party.md": notes}


def crates(label, needle, present=True, **change):
    files = dict(good)
    for k, v in change.items():
        files[{"lock": "Cargo.lock", "table": "docs/third-party-crates.md", "notes": "docs/third-party.md"}[k]] = v
    want(label, run(tree(files)), needle, present)


crates("a table that agrees with Cargo.lock passes", "[crates]", present=False)
crates("a crate that is missing in the table fails", "[crates] new 3.0.0 of Cargo.lock is not in docs/third-party-crates.md",
       lock=lock + '[[package]]\nname = "new"\nversion = "3.0.0"\n' + REG)
crates("a crate of this repository needs no row", "[crates] ours", present=False)
crates("another version fails", "[crates] docs/third-party-crates.md lists aa 1.0.0, which is not in Cargo.lock",
       lock=lock.replace('"1.0.0"', '"1.0.1"'))
crates("a tool that is gone from Cargo.lock fails", "[crates] docs/third-party-crates.md lists gone 1.1.1, which is not",
       table=table.replace("`tool@2.0.0`", "`tool@2.0.0`, `gone@1.1.1`"))
crates("a crate in both lists fails", "[crates] docs/third-party-crates.md lists aa 1.0.0 as linked and as not linked",
       table=table.replace("`tool@2.0.0`", "`tool@2.0.0`, `aa@1.0.0`"))
crates("a row without a licence fails", "[crates] aa 1.0.0 has no licence or no source", table=table.replace("MIT OR Apache-2.0", ""))
crates("a row without a source fails", "[crates] aa 1.0.0 has no licence or no source", table=table.replace("https://x.example/aa", ""))
crates("an MPL crate whose source is not in the notes fails", "[crates] mm 0.5.5 is under MPL-2.0: docs/third-party.md must say",
       notes="nothing\n")
crates("notes that name the dropped phase fail", "[crates] docs/third-party.md sends the reader to phase 15",
       notes=notes + "listed in phase 15\n")
gone = dict(good)
del gone["docs/third-party-crates.md"]
want("a missing table fails", run(tree(gone)), "[check_crates] FileNotFoundError")
# phase nxe1: crates that are built from vendor/ have a table of their own, licence files and a line in the notes
toml = '[package]\nname = "%s"\nversion = "%s"\nlicense = "MIT"\nrepository = "https://x.example/%s"\n'
rows = ("\n## In `vendor/`\n\n| Crate | Version | Licence | Source | Changed | In the program |\n|---|---|---|---|---|---|\n"
        "| ww | 1.1.0 | MIT | https://x.example/ww | only its `Cargo.toml` | no |\n"
        "| i-x | 2.1.0 | MIT | https://x.example/i-x | by `vendor/slint.patch` | yes |\n")
vend = dict(good, **{
    "vendor/ww/Cargo.toml": toml % ("ww", "1.1.0", "ww"), "vendor/ww/LICENSE-MIT": "text", "vendor/ww/src/lib.rs": "",
    "vendor/slint/i-x/Cargo.toml": toml % ("i-x", "2.1.0", "i-x"), "vendor/slint/i-x/LICENSES/GPL-3.0-only.txt": "text",
    "vendor/slint.patch": "", "vendor/README.md": "ours\n",
    "Cargo.lock": lock + '[[package]]\nname = "ww"\nversion = "1.1.0"\n\n[[package]]\nname = "i-x"\nversion = "2.1.0"\n',
    "docs/third-party-crates.md": table.replace("\n## Not in", rows + "\n## Not in"),
    "docs/third-party.md": notes + "ww and i-x\n"})


def vendor(label, needle, present=True, drop=(), **change):
    files = {k: v for k, v in vend.items() if k not in drop}
    for k, v in change.items():
        f = {"lock": "Cargo.lock", "table": "docs/third-party-crates.md", "notes": "docs/third-party.md", "ww": "vendor/ww/Cargo.toml"}[k]
        files[f] = vend[f].replace(*v)
    want(label, run(tree(files)), needle, present)


vendor("crates of vendor/ that are listed, licensed and built from there pass", "[crates]", present=False)
vendor("a crate of vendor/ without a row fails", "[crates] ww 1.1.0 of vendor/ww is not in the vendor/ table",
       table=("| ww | 1.1.0 |", "| vv | 1.1.0 |"))
vendor("a row without its crate fails", "[crates] docs/third-party-crates.md lists vv 1.1.0 in vendor/, where it is not",
       table=("| ww | 1.1.0 |", "| vv | 1.1.0 |"))
vendor("another version in vendor/ fails", "[crates] ww 1.2.0 of vendor/ww is not in the vendor/ table", ww=("1.1.0", "1.2.0"))
vendor("another licence in vendor/ fails", "[crates] ww 1.1.0 of vendor/ww is Apache-2.0; docs/third-party-crates.md says ('MIT',",
       ww=('"MIT"', '"Apache-2.0"'))
vendor("a row of vendor/ without a source fails", "[crates] ww 1.1.0 of vendor/ww is MIT; docs/third-party-crates.md says ('MIT', ''",
       table=("| https://x.example/ww |", "|  |"))
vendor("a crate of vendor/ that comes from a registry fails", "[crates] ww 1.1.0 lies in vendor/ww, but Cargo.lock does not take it",
       lock=('name = "ww"\nversion = "1.1.0"\n', 'name = "ww"\nversion = "1.1.0"\n' + REG))
vendor("a crate of vendor/ that Cargo.lock has not fails", "[crates] i-x 2.1.0 lies in vendor/slint/i-x, but Cargo.lock does not take it",
       lock=('name = "i-x"', 'name = "i-y"'))
vendor("a crate of vendor/ without a licence file fails", "[crates] vendor/ww has no licence file", drop=("vendor/ww/LICENSE-MIT",))
vendor("a crate of Slint without its licence file fails", "[crates] vendor/slint/i-x has no licence file",
       drop=("vendor/slint/i-x/LICENSES/GPL-3.0-only.txt",))
vendor("a patch that is not there fails", "[crates] i-x 2.1.0 is changed by vendor/slint.patch, which does not exist",
       drop=("vendor/slint.patch",))
vendor("a crate of vendor/ that the notes do not name fails", "[crates] docs/third-party.md does not name ww", notes=("ww", "www"))
vendor("a crate of vendor/ is no crate of the lock's table", "which is not in Cargo.lock", present=False)
# the documents and the code in vendor/ are other people's: not read; its README.md is ours
v1 = tree({"docs/final-round.md": "x\n", "vendor/ww/README.md": "[a](gone.md)\n", "vendor/slint/i-x/README.md": "[a](gone.md)\n"})
want("a broken link in a vendored document passes", run(v1), "[links]", present=False)
v2 = tree({"docs/final-round.md": "x\n", "vendor/README.md": "[a](gone.md)\n"})
want("a broken link in vendor/README.md fails", run(v2), "vendor/README.md")
v3 = tree({"docs/final-round.md": "x\n", "docs/hardening/engine.md": "| r1-X-1 | fixed | `a_name_only_vendored_code_has` | c |\n",
           "vendor/ww/src/lib.rs": "fn a_name_only_vendored_code_has() {}\n"})
want("a test name that only vendored code has fails", run(v3), "`a_name_only_vendored_code_has` is not in the code")
v4 = tree({"docs/final-round.md": "x\n", "README.md": "`vendor/gone/a.rs` `vendor/ww/a.rs`\n", "PLAN.md": "", "docs/phase3-spec.md": "",
           "contracts/README.md": "", "vendor/ww/a.rs": ""})
want("a vendor/ path in a main document that is not there fails", run(v4), "[paths] README.md:1: `vendor/gone/a.rs` does not exist")
want("a vendor/ path that is there passes", run(v4), "vendor/ww", present=False)
sys.exit(1 if bad else 0)
