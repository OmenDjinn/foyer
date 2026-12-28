> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Hardening round 2: docs area, fix round 1 (label r2-fix-docs-1)

Branch `h4-docs`, from 09fbdb5. Outcomes: fixed, fixed-doc, already-fixed, wrong, duplicate (of id), deferred (phase N), not-done (reason).
Commits: A = 3637f49 (PLAN, README, spec, api, protocol), B = 841f6dc (final-round, records, Makefile and library.sh comments, spec field kinds),
C = 89215a7 (research notes), D = a73aee6 (scripts/check-docs.py), E = 69ad245 (hardening doc notes), F = 10d6fe7 (themes guide), G = the commit titled "h4 docs: ledger snapshot, one fate per id" (re-fix: reference.md watch default, docs.md round 2 notes and rule `rounds`, ledger snapshot).
"Test" is a check-docs rule (`scripts/check-docs.py`, run by `make check-docs`) or "documentation only". `kinds`, `asks`, `fixeddoc`, `selftest` and the
ledger rule were run against the tree at 09fbdb5 and fail there (kinds, asks), or fail when the record row or the ledger file is removed (fixeddoc, ledger).

| id | outcome | what changed | test | commit |
|---|---|---|---|---|
| r12-BT-11 | already-fixed | checked: `themes/base/NOTICE.md`, `theme.toml` licence and assets_license, `scripts/audit-assets.py` in `make theme-check` and `make audit-assets` (run: 0 problems); spec 9.5 now says the script exists | `make audit-assets` | A |
| K8 | deferred (phase 5) | the rules are written; the setting, the `LCO_TEST_MODE` guard and the fake-clock state-machine test are phase 5; spec 9.5 states that no K8 test exists until then | none | A |
| r16-RA-2 | fixed-doc | PLAN Known gaps: secret settings need the keyring or the opt-in private file (built); extensions are sandboxed where bwrap works, `host.exec` is not, user-folder consent re-asks on a file change | documentation only | A |
| r19-FC-3 | fixed-doc | PLAN defaults row and `docs/hardening/docs.md` r3-RF-9 say the rolling daily copy is built (7 kept); final-round points to that row; README deferred list drops r3-RF-9 | `fates` | A, B |
| r19-PF-1 | fixed-doc | PLAN phase 15 done rule lists the seven requested report items; Known gaps has two empty rows (overlay cannot draw over, cannot be suspended) for phase 11 | documentation only | A |
| r19-PF-10 | fixed-doc | final-round: total time (546 min), a table of four named sittings, T-13 in the desktop sitting, T-29 before T-28, T-3 halves named | documentation only | B |
| r19-PF-12 | fixed-doc | PLAN phase 11 row: paused time not counted as playtime, per-game suspend setting, controls on the overlay, research step (gamescope, Vulkan layer, layer-shell); ask column and final-round Q-31 ask about subtracting paused time from Lutris's playtime | `asks` | A, B |
| r19-PF-4 | fixed-doc | one statement in PLAN, spec 10.2 and final-round Q-3: the frame-cost check is a one-off exception to the one-round rule, asked before phase 4; if declined, a failure at the end re-plans every themed screen | documentation only | A, B |
| r19-PF-7 | fixed | final-round has T-30 (unmatched-game review), T-31 (console screenshots), T-32 (keyring test key), Q-29 (frame-rate logging), Q-30 (non-Lutris favourites and hidden flags), Q-31, Q-32; `check-docs` rule `asks` compares every sentence of a phase row's ask cell with sections 1 to 3 | `asks` (fails at 09fbdb5 on phases 3, 4 and 6) | B, D |
| r19-PF-9 | fixed-doc | Q-16 names the nine facts, the strip of six and the three that move; no mock exists, so the sentence is dropped | documentation only | B |
| r19-SR-1 | duplicate (r3-RM-3) | fixed once in r3-RM-3 | | C |
| r19-SR-2 | fixed-doc | meta-synthesis rule 4c: P1733 confirms only for an item found from the Lutris title; label or year difference keeps it Weak; design text only | documentation only | C |
| r19-SR-7 | fixed | spec 5.2 table: `maturity_rating` chip, `developer` and `publisher` list; `check-docs` rule `kinds` compares the table with reference.md | `kinds` (fails at 09fbdb5) | B, D |
| r3-RF-13 | deferred (phase 10) | disclosed in PLAN (phase 10 row, Known gaps); the user service or postexit marker is phase 10 | none | |
| r3-RF-3 | deferred (phase 11) | disclosed in PLAN, spec 5.10; api.md now says the pause layer is drawn by the overlay process | none | A |
| r3-RF-4 | deferred (phase 13) | disclosed in PLAN (phase 13 row, Known gaps) | none | |
| r3-RF-6 | deferred (phase 8) | decided in phase 8 (PLAN phase 8 row); final-round Q-30 asks the question | none | B |
| r3-RM-3 | fixed-doc | meta-synthesis field 16: ranked rule without the title requirement, with the word test; run over the six recorded movie lists with a scratch script: Batman `Full Trailer`, CS2 `Launch Trailer`, Tekken 7 `Launch Trailer`, PES 2021 its own trailer, Cyberpunk and Gears 5 none (update and operation clips refused); the test itself is phase 5 | scratch script `r2-fix-docs-1/trailer_rule.py` | C |
| r3-RT-5 | duplicate (r6-ST-6) | handled once in r6-ST-6 | | A |
| r3-RT-6 | deferred (phase 11) | `contracts/README.md` already says the Rust app does not write `tokens.json`; mapping onto tokens is phase 11 | none | |
| r6-SF-01 | duplicate (r6-ST-1) | handled once in r6-ST-1 | | A |
| r6-ST-1 | fixed-doc | spec 5.4: right stick row says "not fed yet, wired with the first theme that uses it (phase 6)"; Select, Start, triggers and L3/R3 as built. The `api.slint` comment is in doc_notes (single writer) | documentation only | A |
| r6-ST-3 | fixed-doc | spec 3.11: entering safe mode drops the theme and Rust routes keys to `host.slint`; T-5 row covers a theme that swallows every key | documentation only | A, B |
| r6-ST-6 | fixed-doc | spec 5.4 and 5.5: hints are Rust's labels until a theme override exists (phase 6); "always match the active key map" removed | documentation only | A |
| r5-EP-9 | deferred (phase 5) | protocol 11.4, `docs/hardening/README.md` and the ext-data record row now say phase 5 | documentation only | A |
| P1-UNRESOLVED-docs | fixed | P2-regex-gap: `check-docs.py` NEG list widened (cannot, absent, unavailable, impossible, not yet, neither, nor), the 30 s idle rule matches 30s, 30-second, thirty seconds, and a `selftest` check runs both with positive and negative sentences | `selftest` (the old NEG misses "impossible") | D |
| P1M-7 | fixed-doc | doc-notes-p1.md applied (see Notes); the "performance" and "startup" pointers were the records of areas folded into api (p3-ui-4) and engine (p3-ui-5): pointers fixed, the `fates` message is gone | `fates` | A, B, E, F |
| r27-NF-12 | fixed-doc | api.md and hardening/api.md: the Hub applies each extension setting row at once; dirty/Save/Revert serve theme-driven forms only; recheck when Properties is two-phase | documentation only | A |
| r10-AD-12 | fixed-doc | spec 3.13: media order tile, cover, hero, banner, generated; hero-blur from hero else cover; trailer is only `has_video` | documentation only | A |
| r12-VG-6 | fixed-doc | look sign-off item: final-round Q-32 and the PLAN decision list name the poster look of the Home tiles | documentation only | A, B |
| r12-VG-7 | fixed-doc | Q-32 lists the removed category tabs, the thin ring around the on-screen keyboard's key and the starting key `1` | documentation only | B |
| r4-TA-12 | deferred (phase 11) | api.md says the `pause` layer is drawn by the overlay process and the overlay is token-themed only until phase 11; the `api.slint` sentence is in doc_notes | documentation only | A |
| SP-10 | already-fixed | phase2-spec already says the pills are Details, Properties, actions menu with Favourite and Hide in the menu; the stale tab list in that paragraph is corrected | documentation only | B |
| r10-AH-9 | fixed-doc | spec paths: `crates/lco-ui/src/api/mirror.rs`, module `host.rs`; the missing-field sentence was already right in 5.7 | documentation only | A |
| r19-FC-4 | fixed-doc | README, PLAN, spec 5.x and the `check-docs` message say Skia and femtovg draw backdrop blur, the software renderer does not, cost unmeasured until phase 6 | `stale` (message), `selftest` | A, D |
| r19-FC-5 | fixed-doc | spec 3.12: the first-activation notice for a user theme is "planned, not built"; PLAN decision 3 says the same; final-round and docs.md fate of r3-RT-1 is deferred (phase 5): the theme draws consent, the host gates the answer, host-drawn prompts are in the PLAN phase 5 row | documentation only | A, B |
| r19-FC-6 | fixed-doc | pins list (`image-default-formats` removed), module names, safe-mode sentence, T-5 row for a key-swallowing theme; the placeholder and `--` rule was already in protocol.md (lines 122 to 127) | documentation only | A, B |
| r19-FC-7 | fixed | r10-AD-4 is now deferred (phase 5) in docs.md and final-round; `check-docs` rule `fixeddoc` requires an outcome row in the area record for every fixed-doc fate (all 72 are area docs); a missing LEDGER.json now fails unless `LCO_ALLOW_NO_LEDGER=1` | `fixeddoc`, `ledger` (both shown failing) | B, D |
| r19-PF-11 | fixed-doc | PLAN phase 7 row names the alternate executable, the after-start hook, setting up from Properties, and 28 of 42 games lacking it until the compatdata path exists | documentation only | A |
| r19-PF-13 | fixed-doc | fanart, micro-trailer and video snap in the phase 5 media list and in the planned media roles; attract mode needs that source | documentation only | A |
| r19-PF-15 | fixed-doc | spec 1.2 no longer claims one row per bullet | documentation only | A |
| r19-PF-17 | fixed-doc | Q-1, Q-3, Q-8, Q-22, Q-27 and T-2 in plain words with costs in days or weeks; Low, Medium, High, Very high defined; finding ids removed from PLAN and final-round 5.4 | documentation only | A, B |
| r19-PF-2 | fixed-doc | PLAN phase 11 gate: the spike is a question before phase 11 and the exception to the one-round rule; without an answer the fallback is built first with the daemon behind a switch | documentation only | A |
| r19-PF-5 | fixed-doc | T-1 and spec 10.2: frame time and swap memory decide the engine; idle CPU is reported against 0.8 % with its own target and does not trigger the fallback | documentation only | A, B |
| r19-PF-6 | fixed-doc | Elden Ring replaced by "a third installed Steam game (one of the 28)"; the games line says it needs the phase 8 importer | documentation only | B |
| r19-PF-8 | fixed-doc | four lines with costs under "What I won't do without asking": RetroArch network port, store login files, launch environment (MangoHud), Ludusavi config | documentation only | A |
| r19-SR-3 | fixed-doc | HowLongToBeat stays unimplemented until the site agrees or an opt-in with your identity; no switch exists; IGDB-backed time-to-beat values go into the fields `hltb_main`, `hltb_plus` and `hltb_complete` (ids fixed in phase 3, additive-only, so not renamed; labels do not name a site; the source is in the value's provenance; corrected again in the final checks, PLAN said `time_to_beat_*`) and need the secret store and your key; PLAN and meta-synthesis agree | `stale` (HLTB enabled by default) | A, C |
| r19-SR-6 | duplicate (r19-FC-4) | fixed once in r19-FC-4 | | A |
| r19-SR-8 | fixed-doc | spec 5.4: Tab not normalised to F1, base theme handles aliases; spec 3.9: `--theme-dev <dir>` has no `--mock`, `--route`, `--layer` | documentation only | A |
| r19-SR-9 | fixed-doc | README: every config key except `lutris_bin` and `library_sort` is on the Settings page (checked against hub.rs) | `config` | A |
| r24-DX-24 | fixed-doc | spec item 8 heading and text, PLAN Known gaps and api.md now say one thing about the sandbox as it is at 09fbdb5 (README gained its sentence). Recheck after the ext-run sandbox work (r24) merges | documentation only | A, E |
| r27-CD-11 | fixed-doc | hardening/api.md: row relabelled r22-CC-5 / r18-A1-4 (part), stale as_of note deleted; spec lines named in r10-AH-9 fixed | documentation only | A |
| r27-DL-7 | fixed-doc | 15 s in api.md; the answer rule in api.md and `docs/themes/guide.md`; the `api.slint` and reference text are in doc_notes (api-reference.md is generated) | documentation only | A |
| r3-RF-11 | fixed-doc | feat-synthesis: the system table comes from `es_systems.xml` and libretro `.info`; Playnite reuse is a user decision | documentation only | C |
| r3-RM-10 | fixed-doc | meta-synthesis field 15: modes by default, features behind a second line; check against the pictures is phase 5 | documentation only | C |
| r3-RM-11 | fixed-doc | one User-Agent `LutrisConsole/<ver> (+<project URL>)` everywhere, never an e-mail or `example.invalid`; client is phase 5 | documentation only | C |
| r3-RM-12 | fixed-doc | install size only; prefix as a separate second number; sorting by install size only | documentation only | C |
| r3-RM-8 | fixed-doc | every category name kept in state.db, row re-created on assignment, in all four places; state table is phase 4 | documentation only | C |
| r3-RT-11 | deferred (phase 6) | per-file fallback is the design; the Xbox document's "reject" sentence now says fall back; the bundled-theme check is phase 6 | documentation only | C |
| r3-RT-15 | fixed-doc | theme-xbox360: bow is an opaque overlay above a rectangular clipped trailer, in both places | documentation only | C |
| r6-SE-11 | fixed-doc | protocol.md example no longer shows `"kind": "hls"` (HLS is refused, section 8.3); spec 6.5 says no segment fetch or clip job until phase 5 | documentation only | A |
| r6-SE-12 | fixed-doc | spec 6.3: the Lutris source is a trait test, not a protocol test; no trait yet for achievements, panels and the event subscriber | documentation only | A |
| r6-SF-13 | fixed-doc | spec 9.5: idle cap 900 ms per 60 s, no K8 test until phase 5, no phase 2 golden set; the 0.2 % target is under r23-GP-6 | documentation only | A |
| r6-ST-16 | deferred (phase 6) | spec 9.5 names the plan: one process per theme, 1920x1080, unshipped themes out of the gate | documentation only | A |
| r6-ST-17 | fixed-doc | spec 3.9: bounds drawing is not offered; `ElementHandle` is the mechanism for conformance and lint | documentation only | A |
| r6-ST-2 | fixed-doc | spec 3.8 boot guard: 120 s with focus delivered or clean exit, 30 s UI watchdog, kill after 5 s counted, crash after 2 minutes not counted; the heartbeat is a one-second timer tick, not a frame count | documentation only | A |
| r6-ST-8 | fixed-doc | spec 5.4: layer table (who opens, who answers) and a who-acts paragraph; difference between `osk` (search) and `text-entry` (other fields) | documentation only | A |
| r9-TH-11 | fixed-doc | spec pins no longer list `image-default-formats`; module name `host.rs` | documentation only | A |
| r2a-xd1-13 | fixed-doc | protocol.md: `secret` row says keyring or 0600 file; disable stops the process, a withdrawal on rescan does not (rechecked in fix round 2, see below); content hash covers 5000 files and 64 MiB | documentation only | A |
| r2a-xd2-7 | fixed-doc | protocol 8.3 (no media override yet, 8 refs per role, 20 screenshots), 8.4 and 11.1 (library records live in state.db without a ttl, nothing lists them), sdk-guide section 6 | documentation only | A |
| r2a-mrg-6 | fixed-doc | hardening README and ext-run.md: r11-ET-5, r11-EP-10, r5-EP-3, r11-SS-9 are marked fixed in round 2; Makefile comment and `tests/e2e/library.sh` lose the "needs the h3-themes fix" notes (the hint block is removed; `bash -n` ok) | `make e2e-library` not run (needs a build) | B |

## Fix round 2 (label r2-refix-docs-1)

| id | outcome | what changed | test |
|---|---|---|---|
| v2-docs-1 | fixed-doc | spec 3.11 (the safe-mode paragraph; the finding said 3.12) says `--safe-mode` opens the safe screen and leaves the boot record alone; check-docs `stale` flags "safe-mode ... not implemented" | `stale` (shown failing with the old sentence) |
| v2-docs-2 | fixed-doc | one statement: the theme draws the consent prompts, the host gates the answer (`Dialog.respond`), host-drawn prompts are phase 5. PLAN decision 3, README, spec 3.12 and the PLAN phase 5 row agree with api.md; r3-RT-1 is deferred (phase 5) in docs.md, final-round and here | documentation only |
| v2-docs-3, r2a-xd2-7 | fixed-doc | protocol.md line 114: Steam local extension in phase 5 for playtime and achievements, phase 8 for the library | documentation only |
| v2-docs-4 | fixed-doc | final-round T-7 expects the sandbox line with bwrap; the "not sandboxed" line only with `LCO_EXT_SANDBOX=off` or no bwrap (consent.rs) | documentation only |
| v2-docs-5 | fixed-doc, fixed | final-round K8 is deferred (phase 5) like this table; r3-RM-8, -10, -11, -12 are fixed-doc in final-round like this table. check-docs BACKDROP and NEG now cover "blur-behind" and "n't" forms; selftest lists them. Round 1 record docs.md: the 16 rows whose fate changed in round 2 end with a round 2 note, and the intro points here; new rule `rounds` fails when such a row has no note | `selftest` (shown failing with the old BACKDROP); `rounds` (fails when a note is removed) |
| v2-docs-6 | fixed-doc | protocol.md "recheck" note and the 09fbdb5 hashes in README and sdk-guide are gone. Recheck still open: protocol.md section 9 (a rescan withdrawal does not stop a running process) after h4-ext-run merges, in case its "unreadable manifest is not a withdrawal" change makes it untrue | documentation only |
| v2-docs-7, NEW-checkdocs-ledger-hard-fail | fixed | the ledger rule reads `docs/hardening/ledger-snapshot.json`, a copy of the frozen LEDGER.json (reviewer session ended after round 30); `LCO_LEDGER` overrides; no path outside the repository, so `make check`, `make check-docs` and the gate work on any checkout. The `LCO_ALLOW_NO_LEDGER` default in the Makefile and the gate is gone (the variable still skips the rule on request). `asks` keeps its 50 % rule | `check-docs` with the snapshot: ok; with `LCO_LEDGER=/nonexistent`: fails (rc 1) | G (h4 docs: ledger snapshot, one fate per id) |
| r2a-mrg-6 | fixed-doc | docs.md r11-ET-5 and r6-SE-15, hardening README lines for them and the ext-run.md "not touched in round 1" list point to the round 2 fix | documentation only |
| r2a-xd1-13 | fixed-doc | reference.md section 9 says the poll is off unless `Policy.watch` is set (default `None`, rescan only) and the app sets 10 s (hub_ext.rs); the recheck wording stays only in this file | documentation only |

## Notes

- **Decisions.** Frame-cost check: option 1, a one-off exception before phase 4 (like the pad spike), with Q-3 saying plainly what happens if you decline. Strip of six facts for Q-16. Trailer rule words: launch, official, gameplay, announcement, story, cinematic, full, main, release. User-Agent contact: the project URL.
- **Not applied from doc-notes-p1.md (reason).** `Policy` knobs `long_idle` and `starting_budget`: no document lists the Policy knobs. protocol "metadata.invalidate and refresh in event replies": the text is not in protocol.md any more. Notes about files of other areas (api.slint comments, theme.schema.json perf keys, golden regeneration, the e2e flakiness notes, the engine and themes rows of their own records) belong to those areas or the integrator; the api.slint ones are in doc_notes. `docs/hardening/themes.md` sentence "text floor" is covered by the guide and api.md notes.
- **SIDE notes.** None of r2-side-notes.md is marked docs.
- **Live checks.** Added to final-round: the side-check list, T-30, T-31, T-32.
- **Open recheck.** After the ext-run round 2 merge, reread protocol.md section 9 (disable versus rescan withdrawal), the sandbox text in PLAN, spec item 8 and api.md (r24-DX-24, r2a-xd1-13).

## Docs sync after the merge (label r2-docs-sync)

Done on `phase3` after the integrator (head 4916047), commit titled "h4 docs: ...". Method: every doc note of both passes (`doc-notes-p1.md`, the notes of the round 2 areas, `~/Dev/sandbox/lco-h3/r2c/handoff-*.md` and `docs-*.json`) was checked against the merged code before it was applied; then README, api.md, the guide, the extension docs and the spec were read statement by statement for untrue claims. The test is `scripts/check-docs.py --strict`, `scripts/gen-theme-api-doc.py --check` and the link rule inside check-docs.

**Untrue statements found and fixed (code was the judge):**

| where | was | now |
|---|---|---|
| spec 3.9, guide section 6, README run line | `lutris-console --theme-dev <dir>` adds a folder, watches it and has F5 to F7 | the app's `--theme-dev` takes no folder and only sets `Lco.dev-mode` and `Themes.dev-mode`; live reload, `--mock`, `--route`, `--layer`, `--tour` and `--exit-after-ms` belong to `lco-theme dev`, which has no F5 to F7 |
| spec 7.2 | the fingerprint starts with `cfg:<configpath>` | `svc:<service>:<id>`, else `slug:<slug>`; the config name is only a tie-break; the stale-category rule and its cap |
| spec 3.12, PLAN decision 3, README, spec 1.2 | the theme draws the consent and removal questions, a theme can answer a dialog with no key press, host prompts are phase 5 | the console's own window draws consent, remove, command, open-link and run-command questions; `Dialog.respond(1)` needs an accept press and 300 ms; only the author notice is phase 5 |
| spec 1.3 item 8, spec 3.12, PLAN decision 4, protocol 3a end, sdk-guide section 3 | with a `network` permission the extension has the network; a library's sockets bypass the allowlist | the sandbox has an empty network; only `host.http` reaches out; a library's own sockets fail in the sandbox; a venv that links outside `/usr` does not start |
| spec 1.2, PLAN decision 5 and phase 5 row, final-round Q-2 and section 3 | no Secret Service backend, no network client, keyring arrives in phase 5 | the keyring backend and the HTTP broker are built; the console contacts no site itself |
| spec 3.13 | `Lco.icon` reads a built-in icon set | no built-in set exists; unknown icons give the placeholder |
| spec 3.2 | a higher API minor warns | it is the error `api-minor-newer` |
| spec 3.7 | the code table lacked four codes | `validator-crashed`, `theme-not-found`, `image-format`, `nav-root-unreachable` added |
| spec 6.2, 3.10 | module list named `events.rs`; `lco-ext` and `lco-theme` command lists incomplete | module list matches `crates/lco-ext/src`; `remove`, `enable`, `disable`, `install`, `dev` added |
| spec 7.1, 9.4 | migrations 1 to 3 | migrations 1 to 4 (`0004_hardening.sql`) |
| spec 5.2 | backdrop-blur on Skia only; builders follow the field table later | Skia and femtovg draw it, the software renderer does not (checked in the 1.19.0 femtovg source); the registry and the test that compares it with the table |
| api.slint, api-reference.md, widgets-media.slint, two research banners | "backdrop-blur, Skia only" | Skia and femtovg |
| api.slint `ThemeStore` | "persistent" | in memory for the run, not saved (the hub never writes it; the `theme_store` table is reserved); Q-40 asks |
| api.slint `Extensions.consent`, `respond-consent` | looked usable | inert (the hub neither fills nor handles them) |
| api.slint `Dialog.respond`, `TextEntry.cursor`, `Forms.save` | no gate text; unit unsaid | gate text, characters (not bytes, not graphemes), refusal toast |
| protocol 9, 3a, 12 | a rescan withdrawal never stops a running process; with `network`, the network | a permission change stops it at once, a file change turns `enabled` off and the reaper stops it within 500 ms; unsandboxed writes into the folder lose consent |
| protocol 5, reference 1, README | `host.ui.prompt` is "always cancelled" | it fails with -32004 "the console has no prompt dialog yet" |
| reference 3 | no `Busy` | `CallError::Busy` maps to -32004 "the extension is busy with other requests" |
| README | consent format v2; install flags; `--theme-dev DIR`; no list of env switches | v3 (every byte, 20,000 files, 512 MiB); `--binary`, `--dry-run`, `--yes`; the switches and test hooks listed |
| README, PLAN | tabs "go in phase 4" | already gone; categories and the runner icon are phase 4 |
| README, PLAN | idle 0.27 % only | 0.12 % hidden on a release build (round 2 runs) |
| phase1-spec | `SDL_*` removed from the game's environment; Steam variables decide | `SDL_*` is kept; ancestry and the launch mark decide |
| guide section 6 | the host box can only be hindered "for a moment" (r30-EL-3) | no guarantee against a focus thief; r22-HC-4 is partly fixed |
| spec 8.2, 9.6, 9.2 | no rows for r2-PR-4, r2-TE-5, r2-TE-7, TS-9; gate list | rows added; SLOW=1 and `make check-slow`; conformance runs every route and layer at two sizes in four data cases |

**final-round.md** (task 3): the side checks of both passes are now the S rows with steps, what to look for and minutes, ordered by block (Lutris closed, Lutris open, session-ending last); the builder-only checks are the B rows; Q-33 to Q-40 are the defaults chosen in round 2; section 3 has the new installs (`bwrap`, KWallet, a real Steam, `lco-ext`); section 7 is the end report plan with one row per deliverable of the three requests. The total time is added up by the script that wrote the tables (767 minutes).

**Notes answered without a change (reason):** `docs/hardening/api.md` line 10 now already says phase 5 (the api area fixed it); the core, tests and ext rows named in the notes (core.md SP-07, r4-SD-4, r6-SE-3, docs.md r3-RF-9, tests.md rows, engine.md r3-UL-3) were already correct after the merge, except engine.md r12-HW-1, fixed here. `tests/e2e/focus-guard-test.sh` against unfixed scripts is a builder check (B-3). The theme.schema.json `[perf]` keys no code reads stay documented as reserved (schema description). Not done: the 1.1 mock lists (r18-A1-8) and a generated version list for `api.slint` line 1 (r26-AG-5); both are code in the themes area.

