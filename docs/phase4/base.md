> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Phase 4 row "base": the real bodies of `lco-base` (M1)

Spec 12.1 (rules row, the `lco-base` part), D44, D76, 5.4 (`LCO_NAT`), 5.5. Branch `phase4-base` (worktree
`.worktrees/p4-base`), cut from `phase4` at af53271; commits `p4 base: ...`. Label p4-base-s1, 2026-11-23.
No GUI and no Lutris code ran: every test of this row is a fast unit test with no I/O at run time.

**Result:** `fold` and `natural_cmp` have their real bodies; `FOLD_VERSION` is new (an addition, no M0
signature changed); `play.rs` and `ident.rs` keep the lead's M0 code (no test showed a bug). `lco-base` is
still a leaf crate: its dependencies are `icu_normalizer` and `unicase`, no `lco-*` crate.

## Research first (what exists, what was reused)

| What | Found | Used |
|---|---|---|
| The two crates D44 names, `caseless` and `icu_casemap` | Neither is in `Cargo.lock` or in the local cargo cache (`~/.cargo/registry`), and this work makes no network calls, so neither could be built or run. `icu_casemap` would be the same ICU4X 2.4 family as `icu_normalizer` (Unicode-3.0); `caseless` 0.2 needs `unicode-normalization` (not in the lock either) and its compatibility match is NFKD-based, not the NFKC of D44 | no (B-1) |
| A full case fold already in the lock | `unicase` 2.10.0 (MIT OR Apache-2.0, in the lock through `pulldown-cmark`): `UniCase::to_folded_case` is full folding (`CaseFolding.txt` statuses C and F, no T rows: `ß` gives `ss`, `İ` gives `i` plus U+0307), tables generated 2026-10-05; `no_std`, no dependencies | yes, pinned `=2.10.0` in `crates/lco-base/Cargo.toml` |
| NFKC | `icu_normalizer` 2.4.0 (the M0 stub's crate, workspace pin, in the lock through `url` and `idna`; `icu_normalizer_data` says Unicode 18.0): `ComposingNormalizerBorrowed::new_nfkc` | yes |
| Rust's standard library | `to_lowercase` is not case folding (`Straße` stays `straße`), and it has no normaliser | no |
| Natural order crates | `natord` 1.0.9 is in the lock (through `rspolib`, MIT): it skips white space and its `compare_ignore_case` lowercases one character at a time, so it is neither total nor casefolded, and it is not Lutris's rule. `icu_collator` with numeric ordering (not in the lock) is a UCA collation, a different order from Lutris's. Other crates (`alphanumeric-sort`, `lexical-sort`) are not in the lock | no; written here (about 60 lines) |
| Lutris's own code | `get_natural_sort_key` in `/usr/lib/python3.14/site-packages/lutris/util/strings.py` (the `L/util/strings.py:79-87` of 5.4): split on `[0-9]+`, digit runs `zfill(16)`, the rest `casefold()`, compare the joined keys by code point | the rule of `natural_cmp`; the test `same_order_as_lutris_sidebar_key` ports the key and compares |
| The reference D79 cites | Python 3.14's `unicodedata.normalize("NFKC", s).casefold()` (Unicode 16.0) | the check of every code point below |

**The table that chose the crates** (the `core_cat_names` cases plus the D44 examples; scratch program
`~/Dev/sandbox/lco-p4/p4-base-s1/foldcmp`, built `--offline`):

| Case | M0 stub (NFC, lowercase) | NFKC, lowercase | NFKC, `unicase` | NFKC, `unicase`, NFKC (chosen) |
|---|---|---|---|---|
| NFD = NFC, `Café` = `CAFÉ` = NFD `Café`, `cafe` differs | ok | ok | ok | ok |
| `Straße` = `STRASSE`, `ẞ` = `ss` | fails | fails | ok | ok |
| Turkish `İ` is `i` plus a dot, not `I`; dotless `ı` is not `i`; `I` = `i` | ok | ok | ok | ok |
| tab is not a space; NBSP is a space | NBSP fails | ok | ok | ok |
| `ﬁ`, full-width, `²`, Kelvin sign, Angstrom sign, final sigma | `ﬁ`, full-width, `²` fail | ok | ok | ok |
| 61 characters keep 61 characters (`ß` x 61 gives 122) | ok | ok | ok | ok |
| `ΐ` = its capital `Ϊ́` (only case differs) | n/a | fails | **fails** | ok |

Every code point, NFKC then `unicase` against Python's `normalize("NFKC", c).casefold()`: equal for every
code point assigned in Unicode 16; the 117 that differ are unassigned in Unicode 16 (new in 17 or 18,
e.g. U+0558, U+A7CB). With the last NFKC pass the result differs from Python's only in form (it is
composed again) and folds more pairs together, never fewer.

## What was built (by spec section)

* **D44, `fold.rs`:** `fold(s)` = NFKC, then full case folding (`unicase`), then NFKC again (B-2); ASCII text
  takes a short path (`to_ascii_lowercase`, which is what the full path gives for ASCII, tested).
* **D44, 4.2 and `0005` step d: `pub const FOLD_VERSION: &str = "f1-icu_normalizer-2.4.0-unicase-2.10.0"`**,
  re-exported as `lco_base::FOLD_VERSION`: what data stores in `kv fold.version` (B-3).
* **5.4, `natural.rs`:** `natural_cmp`, the body of `LCO_NAT` (B-4).
* **5.5 (D76), `play.rs`:** no code change; the test `core_play_unknown_predicate` added.
* **4.7, `ident.rs`:** unchanged (its six tests pass).

## Test ids

All in `crates/lco-base`, run by `cargo test -p lco-base` (and so by `check.log` of the gate). "Shown red"
means the test failed on the code named and passed again after it was put back; logs in
`~/Dev/sandbox/lco-p4/p4-base-s1/mut/`.

| Id (full name) | Status | Shown red by |
|---|---|---|
| `core_cat_names` (`fold::tests::core_cat_names`; the fold half, B-6) | ok | the M0 stub body (the parent commit's fold: `straße`); no last NFKC pass (`ΐ`); `to_lowercase` for the case fold |
| `core_play_unknown_predicate` (`play::tests::core_play_unknown_predicate`) | ok | five changes of `play.rs`, each reverted: any non-Lutris source makes a Steam game known; `is_steam` reads only the runner; NaN hours count as time; a non-Lutris source ignored for other games; masking for every game |
| `digit_runs_compare_as_numbers` (`natural::tests::`, M0-7, not ignored) | ok | the M0 stub (`str::cmp`); digit runs as text; no zero skip; last differing digit instead of the first |
| `fold_is_closed_over_case_and_form` | ok | the stub; no first NFKC (U+0345); no last NFKC (8 Greek letters); `to_lowercase` (`ς`); a broken ASCII path |
| `ascii_short_path_equals_the_full_path` | ok | the ASCII path returning the text unchanged |
| `fold_version_names_the_locked_crates` | ok | `FOLD_VERSION` naming `unicase-2.9.0` |
| `case_and_unicode_form_do_not_split_neighbours`, `same_order_as_lutris_sidebar_key`, `natural_cmp_is_a_total_order` | ok | the stub; no fold on the non-ASCII path; no lowercase on the ASCII path; no byte tie-break (Equal for two texts); a prefix sorted last |

The M0 tests (`case_is_folded`, `unicode_form_is_folded`, `accents_are_kept`, `empty_stays_empty`,
`equal_text_is_equal`, `order_is_antisymmetric`, `a_prefix_sorts_first`, the play, ident and fields tests)
are kept and pass. 34 tests, 0.5 s in a debug build (`fold_is_closed_over_case_and_form` walks planes 0
and 1 and the CJK compatibility supplement, 0.4 s).

## Decisions

| # | Decision | Spec place |
|---|---|---|
| B-1 | The fold's crates are `icu_normalizer` 2.4.0 (NFKC) and `unicase` 2.10.0 (full case fold), not `caseless` or `icu_casemap`: those two are not in the lock or the local cache and no network call is made; `unicase` passes the whole table and agrees with Python's `casefold` on every assigned code point. A later move to `icu_casemap` needs only a new `FOLD_VERSION` | D44 (deviation, below) |
| B-2 | **A last NFKC pass after the case fold.** Without it `ΐ` (U+0390) folds to `ι` + U+0308 + U+0301 while its capital `Ϊ́` folds to `ϊ` + U+0301: two names that differ only in case would be two names, against D19 and the doc of `fold`. With it the fold is closed: for every code point of planes 0 and 1, `fold(fold(c)) = fold(c)`, the NFD and NFKD forms and the lowercase fold the same, and the uppercase too except the dotless `ı`. Every example of D19, D44 and D79 gives the same answer (`fold('Café') = 'café'`, `fold('Straße') = 'strasse'`, `cafe` stays apart). The stored fold is in NFKC form | D44 (deviation, below) |
| B-3 | `FOLD_VERSION` is new public API (no M0 signature changed). Its text names the fold's own revision (`f1`) and the two locked versions, uses only file-name-safe characters (0005 puts it in `state.db.bak-fold-<old>-<new>`), and the test `fold_version_names_the_locked_crates` reads `Cargo.lock` at compile time (`include_str!`, no run-time I/O) and fails when either crate's version moves. A change of the fold body must raise `f1` by hand | 4.2, 0005 step d |
| B-4 | `natural_cmp`: fold both names (ASCII names are lowercased on the fly, no allocation); read left to right; two digit runs compare by value at any length (leading zeros skipped, longer run is larger, else the first differing digit); any other pair of characters, a digit against a non-digit included, compares by code point, which is exactly where Lutris's zero-padded key puts a number; the shorter name first; then a tie between different texts is broken by their bytes, so `Equal` only for the same text and the order is total. Differences from Lutris's key: numbers over 16 digits still compare by value, NFKC forms are folded first, and Lutris's ties (`007` and `7`, `Halo` and `halo`) get the byte order | 5.4, 12.1 |
| B-5 | `fold` takes a short path for ASCII text; `natural_cmp` folds non-ASCII names per call. Measured in release (scratch `~/Dev/sandbox/lco-p4/p4-base-s1/natbench`, machine load about 5): one sort of 5000 ASCII names, 1.5 ms (65,566 comparisons); with about 20 percent accented names, 5.0 ms; 5000 folds, 0.7 ms. Outside SQLite, so not the `bench_rules_5000` answer | 5.9, 12.5 |
| B-6 | `core_cat_names` in `lco-base` holds the fold half of the 10.1 description (NFD and NFC, `Café` = `CAFÉ` = NFD `Café` and `cafe` apart, `ß` and `SS`, Turkish `İ`, 61 characters, empty, tab, NBSP, the reserved names folded). The other half (the five message texts of 6.3, the D19 normalisation, `builtin_names()`) needs the category writer's validator, which does not exist and cannot live under a leaf crate test unless the validator moves into `lco-base`; one id can only be in one crate (`lint_check_partial_steps_by_merge`). Contract note 3 asks the lead to split the id | 10.1, 10.6, 10.7 |
| B-7 | 10.7 calls `core_play_unknown_predicate` and `core_cat_names` "lutris's"; this step (the base row) wrote both, so their `tests/gate/owners.txt` rows belong under merge `base`, crate `lco-base` (contract note 4) | 10.7 |
| B-8 | `core_play_unknown_predicate` pins the predicate on the fixture games of 5.5 (Steam with Lutris hours and date, only a console session, only an extension row, no row, a `steam` row, uninstalled Steam with a blank runner, runner `steam` with no service, and the non-Steam cases with 0 h, NaN, negative, a date only, a console session) and checks that a Steam game is unknown exactly when it is masked. That the row builder, `detail_of` and `t_play` agree with it is the job of `rules_play_steam_uninstalled` and `ui_detail_fields_steam_unknown` (they need the other crates) | 5.5 |

## Deviations from the spec (with reasons)

* **D44 says "NFKC then Unicode case-fold, from one pinned crate (... between `caseless` and `icu_casemap`)".**
  Built: two pinned crates, `icu_normalizer` and `unicase` (B-1), and NFKC again at the end (B-2). Reason
  for the crates: the two named are not available without a network fetch; reason for the last pass: the
  literal formula leaves eight Greek case pairs apart.
* **5.4 says `LCO_NAT` is "the same idea as Lutris's sidebar key".** It is, with the three differences of
  B-4 (all at ties or beyond Lutris's 16-digit padding).

## Contract notes (exact text for the lead)

1. `docs/phase4-spec.md` D44, replace "`fold(s)` = NFKC then Unicode case-fold, from one pinned crate (the
   build agent picks between `caseless` and `icu_casemap` by running the 61-character, NFD and Turkish-i
   test table of `core_cat_names`; the crate version is stored in `kv fold.version`, and a change of version
   recomputes every `name_fold` at start)" with "`fold(s)` = NFKC, then Unicode full case-fold, then NFKC
   again (the last pass composes what the case fold took apart, so `ΐ` and `Ϊ́` are one name), from two
   crates pinned exactly, `icu_normalizer` 2.4.0 and `unicase` 2.10.0 (chosen in M1 by the table of
   `core_cat_names`, `docs/phase4/base.md`); `lco_base::FOLD_VERSION` names them and is stored in
   `kv fold.version`, and a change of it recomputes every `name_fold` at start)". In the same row replace
   "`fold` = NFKC, then Unicode full case-fold." with "`fold` = NFKC, then Unicode full case-fold, then
   NFKC."
2. `docs/phase4-spec.md` 12.5, replace "The pinned fold crate and its version (D44): chosen in M1 by the
   `core_cat_names` table." with "The fold crates (D44): chosen in M1, `icu_normalizer` 2.4.0 and `unicase`
   2.10.0, `FOLD_VERSION` `f1-icu_normalizer-2.4.0-unicase-2.10.0` (`docs/phase4/base.md`)." In 12.1 (rules
   row) and 4.2, "the pinned fold crate" becomes "the pinned fold crates".
3. `core_cat_names` is two tests in one id (B-6). Proposed text for 10.1, replacing its bullet:
   "`core_cat_names` (in `lco-base`, the fold): NFD against NFC, `Café` = `CAFÉ` = NFD `Café` and `cafe`
   different, `ß` against `SS`, Turkish `İ`, 61 characters, empty, tab and NBSP. `core_cat_name_rules` (in
   `lco-core`, lutris): the D19 table with the exact message text of 6.3 for each rule, including `.x`,
   `all`, `favorite`, `Favourites` and `Favorites` (refused: a built-in tab name), the built-in set from
   `builtin_names()`, 61 characters, empty, tab and NBSP." The other way (the D19 normaliser and its
   messages move into `lco-base`, so data's tag and status names and lutris's category names share it)
   would keep one id but adds API to the leaf crate; the lead decides.
4. `tests/gate/owners.txt` (e2e-gate's file, from the lead): rows `core_cat_names | base | lco-base` and
   `core_play_unknown_predicate | base | lco-base`, and 10.7's "are lutris's" changed to "are base's".
5. Root `Cargo.toml` comment above `icu_normalizer` (not this row's file): replace "# fold stub (lco-base,
   phase 4 M0); already in the lock file through url -> idna. The rules agent may replace it (D44)." with
   "# NFKC of the fold (lco-base, D44); already in the lock file through url -> idna. Its case fold,
   unicase, is pinned in crates/lco-base/Cargo.toml; a version change of either changes lco_base::FOLD_VERSION."
6. `docs/phase4/api-rules.md` (M1 exit, rules) should list `pub const FOLD_VERSION: &str` next to `fold`.

## For the final round

Nothing new to ask. Two facts the end report can say in plain words: the fold is the same in every
language (in Turkish, `İzmir` and `izmir` are two names, `IZMIR` and `izmir` one), and NFKC makes `Halo²`
and `Halo2` (or a name with a non-breaking space and one with a space) the same name. The cost of
`LCO_NAT` and `fold` inside a 5000-row query is still `bench_rules_5000` (already listed in the record).

## Open items

* `make JOBS=3 check-partial MERGE=base` was not run: the gate (`phase4-gate`) is not merged into
  `phase4` yet (head af53271), so `tests/check-all.sh` has no `check-partial` and there is no
  `tests/run-id.sh`. The integrator runs it after merging this branch.
* Not done here (later steps of the rules row): `sort.rs` calling `natural_cmp` and `play_total_unknown`,
  `search.rs` unchanged with `search_matching_unchanged`, the `LCO_NAT` and `fold` SQL functions in
  `lco-rules`. Data stores `FOLD_VERSION` in `kv fold.version` and runs the re-fold (`migrate_fold_version_bump_populated`).
* The fold of a newly assigned character can still change with a later Unicode version; `FOLD_VERSION`
  changes with the crate versions, so the re-fold runs then.

## Resume check (2026-11-24, label p4-base-s1, second session)

The first session stopped after 81df723 without a report (the project was paused on 2026-11-23 and the
machine rebooted). The tree was clean. This session re-read the four commits against the step and the
spec (12.1 rules row, D19, D44, D76, D79, 5.4, 5.5, 10.1, 10.6, 10.7) and found nothing missing for this
step. Code change: one, doc only (115d939: `[`fold`]` in `lib.rs` was ambiguous between the module and the
function, so `cargo doc` with `-D warnings` failed; now `mod@fold`).

* **Shown red again** (logs in `~/Dev/sandbox/lco-p4/p4-base-s1/mut2/`, each edit reverted with
  `git checkout`): `core_cat_names` on the M0 stub fold (`straße` against `strasse`);
  `digit_runs_compare_as_numbers` on the M0 stub `natural_cmp` (`str::cmp`, `Game 2` after `Game 10`);
  `core_play_unknown_predicate` with `is_steam` reading only the runner (the uninstalled Steam game).
* **Suite, re-run** (logs in the same scratch folder): `cargo test -p lco-base`: 34 passed, 0 ignored, 0.5 s.
  `cargo clippy -p lco-base --all-targets -- -D warnings`: clean. `cargo fmt -p lco-base --check`: clean.
  `cargo doc -p lco-base --no-deps` with `RUSTDOCFLAGS=-D warnings`: clean after 115d939.
  `cargo test --workspace -j 3 --no-fail-fast` (display, Wayland, PipeWire and session-bus variables unset,
  `LCO_REQUIRE_SANDBOX=1`): 1451 passed, 15 ignored (the fixture and hidden-sandbox tests of `lco-core` and
  others, all with a reason), **1 failed: `lco-desktop` `private_bus::real_code_paths_against_stand_in_services`**,
  which is not this row's (below).
* **That failure is a race in `lco-desktop`, not this branch.** No crate of the workspace depends on
  `lco-base` at this head (`cargo tree -i lco-base` lists only itself), and this branch changes only
  `lco-base`, its lock line and docs. The test failed in 3 of 5 runs while the 1-minute load was about 24
  (other agents building), each time with `Busy` at a different line (408, 412, 541) right after an earlier
  request had returned. Cause, by reading `RealPower::perform` (`crates/lco-desktop/src/power.rs`, from h4
  afaf344): the spawned task sends the answer on the oneshot channel and only then drops `_guard`, which
  clears `pending`; the D-Bus runtime has one worker thread, so the caller can return and start the next
  request before the guard is dropped, and that request sees `pending` still set. A likely fix is to drop
  the guard before `tx.send(r)` (the request has ended by then; the give-up path keeps `pending` set until
  the task ends, as now). Not changed here: `lco-desktop` is not this row's.
* **`phase4-data` has already merged this branch at 81df723** (its commit 90fd64c, for `FOLD_VERSION` in
  migration 0005). The fold body and `FOLD_VERSION` must not change without a note to data; 115d939 and
  this record are doc only, so data's copy stays correct.
* **`make JOBS=3 check-partial MERGE=base` was still not run:** `phase4` is still at af53271 and the gate
  branch (`phase4-gate`, f02b8a9) is not merged into it. The gate's draft `tests/lint/ids.py` matches a
  cargo test by the last segment of its path, so `fold::tests::core_cat_names` and
  `play::tests::core_play_unknown_predicate` count as `core_cat_names` and `core_play_unknown_predicate`
  (read only, from the gate's worktree).
* **One more note on `fold_is_closed_over_case_and_form`:** it checks the fold against Rust's own case
  tables (`char::to_lowercase` and `to_uppercase`; Unicode 17.0 in rustc 1.99.1, the toolchain here). A
  later toolchain with a newer Unicode could add a case pair that `unicase` 2.10.0 does not know, and the
  test would then fail with no change in this crate. That failure is real (two spellings of one name would
  fold apart): the answer is a newer `unicase` and a new `FOLD_VERSION`, not a change to the test.
* User data: no difference between `user-data-start-2.txt` and `user-data-end-2.txt`; `pga.db` size and mtime
  equal in `pga-start-2.txt` and `pga-end-2.txt`; `~/.config/lutris` does not exist. No Lutris code ran and no GUI was
  started.

## Verification 1 (2026-11-24, label p4-base-fix1)

Two findings, one gap: nothing tied `FOLD_VERSION` to what `fold` gives, and the NFKC tables
(`icu_normalizer_data`, which `icu_normalizer` 2.4.0 asks for as `~2.4.0`) were not in it. Fixed in
94e59b0, 5bc6641 (comment) and ad467f8. `FOLD_VERSION` is now
**`f1-icu_normalizer-2.4.0-icu_normalizer_data-2.4.0-unicase-2.10.0-8686587545c9a0d4`**. No line of
`fold`, `fold_unicode` or `natural_cmp` changed, so no fold answer changed.

| Id | Outcome | What changed | Test |
|---|---|---|---|
| p4-base-v1-spec-3 | fixed | `FOLD_VERSION` names `icu_normalizer_data` and its locked version. `fold_version_names_the_locked_crates` reads the three versions from `Cargo.lock`. A new test reads the data crates of `icu_normalizer` from the lock (`*_data` in its `dependencies`), checks each one is named, and checks that moving any one of the three crates in a copy of the lock text changes the expected version | `fold_version_names_the_locked_crates`, `each_fold_crate_moves_the_version` |
| p4-base-v1-defects-1 | fixed | `FOLD_VERSION` ends with a 64-bit FNV-1a digest of what `fold` gives on a fixed set of texts (B-10). The test computes the digest and fails, printing the new value, until `FOLD_VERSION` ends with it. So the answers cannot change without a new `FOLD_VERSION`, and a new `FOLD_VERSION` makes data fold every stored name again. A comment at `fold_unicode` says so | `fold_version_names_the_fold_digest` |

**Shown red** (logs in `~/Dev/sandbox/lco-p4/p4-base-fix1/mut/`; each edit reverted with `git checkout`):

* Before the fix, on 76b1a30: the finding's mutation (NFKD instead of NFKC as the first pass) passed all
  34 tests with exit 0 (`before_nfkd_first.log`), as the finding said.
* After the fix: the same mutation fails `fold_version_names_the_fold_digest` and nothing else
  (`m1_nfkd_first_final.log`). NFC as the first pass fails the digest and `fold_is_closed_over_case_and_form`
  (m2). No last NFKC pass fails the digest, `core_cat_names` and the closure test (m4). The ASCII path
  returning the text unchanged fails the digest and seven other tests (m5). The last hex digit of the
  digest changed fails the digest test (m10).
* The crates part: `FOLD_VERSION` naming `icu_normalizer_data-2.4.1` (m6), or leaving the data crate out
  (m7), fails `fold_version_names_the_locked_crates`. Leaving it out of the test's crate list (m8) fails
  that test and `each_fold_crate_moves_the_version`. The parent's rule, with the data crate in neither the
  list nor `FOLD_VERSION` (m9), still passes `fold_version_names_the_locked_crates` and fails
  `each_fold_crate_moves_the_version` (`icu_normalizer_data makes the fold: FOLD_VERSION must name it`).
* One mutation passes every test: NFC instead of NFKC as the **last** pass (m3, `m3_last_pass_nfc_final.log`).
  It gives the same answer for every text. After the first NFKC no character has a compatibility
  decomposition, and the case fold maps each character on its own. The digest walk folds every code point
  that could carry one, and with NFC no answer changed. So no character the case fold gives has a
  compatibility decomposition, and NFC equals NFKC on every result. The guard is meant to pass this kind of
  change: a refactor that keeps every answer needs no re-fold.

**Decisions** (they add to B-3; B-3's "a change of the fold body must raise `f1` by hand" now holds only for a
change the digest set cannot see):

| # | Decision | Spec place |
|---|---|---|
| B-9 | The digest is part of `FOLD_VERSION`'s text, not a separate constant kept beside it. A separate number could be updated alone; this way the only way to pass after the answers change is a new `FOLD_VERSION`, and that is what triggers data's re-fold (4.2, 0005 step d). `f1` stays the fold's own revision, raised by hand for a change outside the set. The text stays file-name safe and is 81 characters long, so a backup name `state.db.bak-fold-<old>-<new>` is under 200 characters | D44, 4.2 |
| B-10 | The digest set: every code point of planes 0 and 1 and of the CJK compatibility supplement, unassigned ones included (the same range as `fold_is_closed_over_case_and_form`). Each of those that the fold or NFKD changes, Hangul syllables aside, followed by each of 8 marks (U+0301, 0308, 0307, 0323, 0342, 0345, 0338, 3099). 16 letters (Latin and Greek in both cases, `İ`, `ı`, `ῌ`, `ᾳ`) followed by each ordered pair of those marks. The 22 names of `core_cat_names` and this record. A one-off walk over the other 982,496 code points found none that the fold, NFKD, `to_lowercase` or `to_uppercase` changes (`~/Dev/sandbox/lco-p4/p4-base-fix1/outside-mapped-range.log`). Walking every plane took 2.5 s in a debug build, against 0.56 s for this set, so it was not kept. A move of the data crate also fails the lock test, so a mapping a later Unicode version adds outside this range is still caught | D44 |
| B-11 | The digest is FNV-1a 64 from the crate `fnv` 1.0.7 (MIT OR Apache-2.0, already in the lock through `femtovg`). It is a dev-dependency pinned `=1.0.7`, so `Cargo.lock` gains one line in `lco-base`'s list. FNV-1a is a fixed algorithm. The standard library's `DefaultHasher` was not used: its algorithm may change between Rust releases. `sha2` 0.10.9 is in the lock too, but the digest only has to catch an accidental change, so it is not needed | 12.1 (research first) |
| B-12 | `icu_normalizer_data` is not pinned in `crates/lco-base/Cargo.toml`. It would be a dependency the code never names. The lock already holds it at 2.4.0, and any move now fails `fold_version_names_the_locked_crates` | D44 |

**Note to the data row** (data merged this branch at 81df723 with the old text): `FOLD_VERSION` changed text,
not meaning. Data's code at ae3c8ad uses the constant everywhere (`migrate_tests.rs`, `db.rs`; its old
value in tests is its own `OLD_FOLD = "f0-old"`), and no copy of the old text was found on `phase4-data`
(`git grep "f1-icu"`). So data needs no change: it picks up the new text when it merges this branch or
when both reach `phase4`. Not sent as a message (workflow agents are not messaged); it is in this record
and in the report.

**Contract notes** (exact text for the lead; they replace the version text in notes 2 and 5 above):

7. `docs/phase4-spec.md` 12.5, in the sentence of note 2, replace "`FOLD_VERSION`
   `f1-icu_normalizer-2.4.0-unicase-2.10.0`" with "`FOLD_VERSION`
   `f1-icu_normalizer-2.4.0-icu_normalizer_data-2.4.0-unicase-2.10.0-8686587545c9a0d4` (the fold's
   revision, the three locked crates, and a digest of what `fold` gives, checked by the `lco-base` tests)".
8. Root `Cargo.toml`, the comment of note 5: replace "a version change of either changes
   lco_base::FOLD_VERSION." with "a version change of it, of icu_normalizer_data (its NFKC tables) or of
   unicase changes lco_base::FOLD_VERSION."

**Found while building the digest set, not changed** (data already folds with this body, D44; for the lead): `ῇ`
(U+1FC7) folds to `ῆ` + `ι` (U+1FC6 U+03B9), and its title-case form `ῌ͂` (U+1FCC U+0342, from
`SpecialCasing.txt`) folds to `η` + `ῖ` (U+03B7 U+1FD6). The two stay two names. Python's
`normalize("NFKC", normalize("NFKC", s).casefold())`, the D79 reference, gives the same split. The closure
test checks lowercase and uppercase only (`to_uppercase` of U+1FC7 is U+0397 U+0342 U+0399, which folds
like U+1FC7); Rust has no title case. Unicode's own compatibility caseless match (D146) starts with NFD and
would join them. It affects only a capital Greek eta, alpha or omega carrying both a perispomeni and an
iota subscript in a category name.

**Suite** (logs in `~/Dev/sandbox/lco-p4/p4-base-fix1/`, on ad467f8):

* `cargo test -p lco-base`: 36 passed, 0 ignored, 0.6 s (`final-test-lco-base.log`).
* `cargo clippy -p lco-base --all-targets -- -D warnings`: clean. `cargo fmt -p lco-base --check`: clean.
  `cargo doc -p lco-base --no-deps` with `RUSTDOCFLAGS=-D warnings`: clean.
* `cargo test --workspace -j 3 --no-fail-fast` (display, Wayland, PipeWire and session-bus variables unset,
  `LCO_REQUIRE_SANDBOX=1`): 1454 passed, 0 failed, 15 ignored (`workspace-test.log`). The
  `private_bus` race noted in the resume check did not show this time. `cargo clippy --workspace
  --all-targets -- -D warnings`: clean. `scripts/check-docs.py`: ok.
* `make JOBS=3 check-partial MERGE=base` was **not run**: `phase4` is still at af53271 and the gate
  (`phase4-gate`) is not merged into it, so there is no `tests/run-id.sh` and no `check-partial` here.
* User data: no difference between `user-data-start.txt` and `user-data-end.txt`. `pga.db` size and mtime
  were the same at the start and the end, and `~/.config/lutris` does not exist. No Lutris code ran and no
  GUI was started.
