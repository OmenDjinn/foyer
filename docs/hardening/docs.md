> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Hardening record: docs area

Fix round 1 (label fix-docs-1), branch `h3-docs`. Outcomes: fixed, fixed-doc, already-fixed, wrong, deferred (phase N), not-done (reason). Every row of this area is a document change; where a claim could be checked automatically it is checked by `scripts/check-docs.py` (it is run by `make check-docs`, which `make check` and so `make check-all` depend on; it fails on the text at 3e41f80, 22 problems, and passes now). Rows of earlier rounds stay. Round 2 changed the fate of some ids: such a row ends its "what changed" cell with "(round 2: <outcome>, see r2-docs.md)", and [r2-docs.md](r2-docs.md) has the current fate (`make check-docs`, rule `rounds`, fails when a row differs from round 2 and has no such note).

| id | outcome | what changed | test | commit |
|---|---|---|---|---|
| r10-AD-4 | deferred (phase 5) | The Core field table (id, kind, group, order, direct or Details) is written in phase3-spec 5.2; the fillers and the Details split are built in phase 5 | check-docs.py must (Core field table) | e92b514 |
| SP-11 | fixed-doc | phase2-spec: retry is FOCUS_RETRY 650 ms | check-docs.py retry | 7462598 |
| ST-6 | fixed-doc | Tracker anchored on the wrapper: limit written in phase2-spec section 1, README Behaviour notes, PLAN decision 10 | reading crates/lco-core/src/tracker.rs | 7462598 |
| K8 | fixed-doc | Trailer rule (setting, off in test mode, paused when inactive or a game runs, not in idle CPU) in phase2-spec 9, phase3-spec 5.6, PLAN phase 5 (round 2: deferred (phase 5), see r2-docs.md) | no automatic test (documentation only); links checked by check-docs.py (links) | 7462598 |
| r16-RA-5 | fixed-doc | api.md: clean_env keeps SDL_*, todo!() markers corrected, Config, PadEvent, flag list, historical markers | check-docs.py stale (clean_env), padevent | a893bd3 |
| r3-RF-1 | fixed-doc | Superseded banners on feat-extension-api, theme-synthesis, theme-extension-points; plugin lines marked; round 2: meta-synthesis Video section marked superseded by libmpv (r3-RF-16); the three paths that do not exist (`scripts/audit-assets.py`, `themes/lco/fonts/`, `tests/contracts/token_names.v1.txt`) now say planned or not written | check-docs.py paths (backticked repo paths exist or the line says planned); links | 0d071e5, round 2 (see git log, "h3 docs: check-docs in make check") |
| r3-RF-12 | fixed-doc | PLAN: table 4a-4e to 11/11b/11c, 4a spike gates phase 11, hotkey fallback (keyboard shortcut, no takeover); note in feat-synthesis | no automatic test (documentation only); links checked by check-docs.py (links) | a893bd3 |
| r3-RF-13 | deferred (phase 10) | PLAN phase 10 row and known gaps: no game is covered while the console is not running; option decided in phase 10; note in feat-synthesis | none: design recorded, built in the named phase; links checked by check-docs.py (links) | a893bd3 |
| r3-RF-14 | fixed-doc | PLAN phase 5 row and risks row D, final-round Q-4: HLTB opt-in, IGDB game_time_to_beats primary | no automatic test (documentation only); links checked by check-docs.py (links) | a893bd3 |
| r3-RF-3 | deferred (phase 11) | Known gap recorded in PLAN, phase3-spec 5.10 and feat-synthesis; theming the overlay is phase 11 | none: design recorded, built in the named phase; links checked by check-docs.py (links) | a893bd3 |
| r3-RF-4 | deferred (phase 13) | Open mechanism and known gap recorded in PLAN and feat-synthesis; built in phase 13 | none: design recorded, built in the named phase; links checked by check-docs.py (links) | a893bd3 |
| r3-RF-5 | deferred (phase 8) | Real write set of service.load() and private-copy rule recorded in feat-synthesis and PLAN phase 8; importer is phase 8 | none: design recorded, built in the named phase; links checked by check-docs.py (links) | a893bd3 |
| r3-RF-6 | deferred (phase 8) | Decision point recorded in PLAN phase 8 and feat-synthesis | none: design recorded, built in the named phase; links checked by check-docs.py (links) | a893bd3 |
| r3-RF-7 | deferred (phase 7) | Steam-runner hooks and extras gap recorded in PLAN phase 7 and feat-synthesis | none: design recorded, built in the named phase; links checked by check-docs.py (links) | a893bd3 |
| r3-RF-8 | deferred (phase 12) | Design rule (back up before restore, own retention, no empty on-close backup) recorded in PLAN phase 12 and feat-synthesis | none: design recorded, built in the named phase; links checked by check-docs.py (links) | a893bd3 |
| r3-RM-1 | fixed-doc | meta-synthesis and PLAN: HLTB opt-in, no browser identity spoofing, asked in the final round | check-docs.py stale (HLTB default) | 0d071e5 |
| r3-RM-2 | fixed-doc | meta-synthesis: appdetails filters must include basic; fixture test is phase 5 | no automatic test (documentation only); links checked by check-docs.py (links) | 0d071e5 |
| r3-RM-3 | fixed-doc | meta-synthesis: ranked trailer choice replaces the highlight and deny-regex rule | no automatic test (documentation only); links checked by check-docs.py (links) | 0d071e5 |
| r3-RM-4 | fixed-doc | meta-synthesis: one Wikidata P1733 confirmation rule, no label veto | no automatic test (documentation only); links checked by check-docs.py (links) | 0d071e5 |
| r3-RT-2 | fixed-doc | feat-synthesis phases 3 and 6 marked superseded, PLAN says theme synthesis is authoritative | no automatic test (documentation only); links checked by check-docs.py (links) | 0d071e5 |
| r3-RT-3 | fixed-doc | theme-synthesis plugin lines marked superseded by protocol.md; host built before themes noted | no automatic test (documentation only); links checked by check-docs.py (links) | 0d071e5 |
| r3-RT-5 | fixed-doc | theme-synthesis key table marked superseded by phase3-spec 5.4 (round 2: duplicate (r6-ST-6), see r2-docs.md) | no automatic test (documentation only); links checked by check-docs.py (links) | 0d071e5 |
| r3-RT-6 | deferred (phase 11) | contracts/README.md and PLAN: lco-ui does not write tokens.json at 3e41f80; written when the overlay is rebuilt | none: design recorded, built in the named phase; links checked by check-docs.py (links) | 60441db |
| r3-RT-7 | fixed-doc | anim_hz_cap and fps-cap claims dropped from specs and research; phase 6 ambient animation rule added ; round 2: console-spec-xbox360, theme-synthesis 3 and 13 fixed; the unused `perf` keys in theme.schema.json now say they are not read (the schema file's keys stay, themes area) | check-docs.py stale (anim_hz_cap, cap animation at 60 fps, trailer capped at 30 fps) | 0d071e5, round 2 (see git log, "h3 docs: check-docs in make check") |
| r3-RT-8 | fixed-doc | Slint 1.19 backdrop-blur facts (Skia only, costly) corrected in theme-synthesis, PLAN appendix B, README, phase3-spec; round 2: also theme-synthesis section 13, console-spec-ps5, docs/themes/api-reference.md (generated, so the comment in themes/lco/api.slint was changed and the file regenerated) and the comment in themes/lco/widgets-media.slint | check-docs.py stale (no backdrop blur, in .md and .slint files); first checked in the Slint 1.19.0 compiler docs (builtin_elements.rs: backdrop-blur, Skia only) | 0d071e5, round 2 (see git log, "h3 docs: check-docs in make check") |
| r6-SF-05 | fixed-doc | docs/final-round.md with the fate of every ledger id; phase3-spec section 8 marked historical | check-docs.py ledger, must (fate table) | afcc678 |
| r6-SF-07 | fixed-doc | phase3-spec sections 8 and 10 marked historical | no automatic test (documentation only); links checked by check-docs.py (links) | e92b514 |
| r6-SF-09 | fixed-doc | phase3-spec 1.2 one row per request bullet, 6.3 Steam playtime note, phase 15 end report in PLAN, Details binding named | no automatic test (documentation only); links checked by check-docs.py (links) | e92b514 |
| r6-ST-5 | fixed-doc | final-round 5.3: what was ported, which behaviours have tests, no old-vs-new golden comparison exists | no automatic test (documentation only); links checked by check-docs.py (links) | afcc678 |
| r6-ST-6 | fixed-doc | phase3-spec 5.5: Nav.zone read points and the refresh delay | no automatic test (documentation only); links checked by check-docs.py (links) | e92b514 |
| r7-PC-1 | fixed-doc | PLAN: tabs removal and runner icon, Details button, hidden screen, category management; phase 2 done except the tabs | no automatic test (documentation only); links checked by check-docs.py (links) | a893bd3 |
| r7-PC-2 | fixed-doc | PLAN: Steam playtime and achievements from local files in phase 5; unplayed rules use Lutris data before phase 10 | no automatic test (documentation only); links checked by check-docs.py (links) | a893bd3 |
| r7-PC-5 | fixed-doc | PLAN 'In short': pga.db, per-game yml, dated backups, running Lutris can overwrite | no automatic test (documentation only); links checked by check-docs.py (links) | a893bd3 |
| r7-PT-1 | fixed-doc | PLAN status and row 1,2; phase 2 live checks in PLAN and final-round | no automatic test (documentation only); links checked by check-docs.py (links) | a893bd3 |
| r7-PT-2 | fixed-doc | Phase 3 live checks in PLAN row 3 and final-round T-1 to T-8 | no automatic test (documentation only); links checked by check-docs.py (links) | a893bd3 |
| r7-PT-5 | fixed-doc | Same fix as r7-PC-5: real write list and ask list | no automatic test (documentation only); links checked by check-docs.py (links) | a893bd3 |
| r7-PT-6 | fixed-doc | PLAN ask list: network, Steam files, KWin script, sudo installs, saves restore, suspend, each with its cost | no automatic test (documentation only); links checked by check-docs.py (links) | a893bd3 |
| r7-PT-7 | fixed-doc | PLAN requests table: dropped items with a phase each and the end report in phase 15 | no automatic test (documentation only); links checked by check-docs.py (links) | a893bd3 |
| r7-PT-9 | fixed-doc | PLAN: drafts, additive-only, 'What may still change' | check-docs.py stale (frozen) | a893bd3 |
| SP-09 | fixed-doc | Playing Now card deviation in phase2-spec 3 and README | reading themes/base/components/sidepanel.slint | 7462598 |
| SP-10 | fixed-doc | phase2-spec game page: Details, Properties, actions pills; Favourite and Hide moved (round 2: already-fixed, see r2-docs.md) | reading themes/base/screens/game.slint | 7462598 |
| SP-12 | fixed-doc | api.md refreshed (same fix as r16-RA-5) | check-docs.py stale (clean_env), padevent | a893bd3 |
| r10-AT-13 | fixed-doc | phase3-spec 5.7: fill_missing_struct_fields; mirrors_match_api_slint is the guard; mirror path corrected | check-docs.py must (fill_missing_struct_fields) | e92b514 |
| r12-HW-8 | fixed-doc | phase1-spec: no Ctrl+Q | check-docs.py stale (Ctrl+Q) | e92b514 |
| r12-TM-4 | fixed-doc | phase1-spec: no Ctrl+Q | check-docs.py stale (Ctrl+Q) | e92b514 |
| r16-RA-10 | fixed-doc | README and PLAN: writes favourites and hidden with a dated backup | check-docs.py stale (read-only) | a893bd3 |
| r16-RA-11 | fixed-doc | README config block: LCO_TOKENS_FILE removed, library_sort Library-only, ui.toml; also api.md and feat-theme-media | check-docs.py stale (LCO_TOKENS_FILE), config | a893bd3 |
| r16-RA-13 | fixed-doc | README Install lists installed files and what --purge removes and keeps; round 2: --purge also deletes the theme and extension settings, `ui.toml` and `config.toml` (comments too) | tests/install-test.sh already checks what install and uninstall do; the README text was checked by reading against the scripts | a893bd3 |
| r16-RA-14 | fixed-doc | README Layout: lco-desktop, contracts and docs lines | no automatic test (documentation only); links checked by check-docs.py (links) | a893bd3 |
| r16-RA-6 | fixed-doc | PLAN status line, phase 3 row, decision 5 (keyring) | check-docs.py stale (starting, frozen) | a893bd3 |
| r16-RA-8 | fixed-doc | README key table: Guide, Tab and F1 cell | no automatic test (documentation only); links checked by check-docs.py (links) | a893bd3 |
| r3-CD-7 | fixed-doc | api.md and phase2-spec: backup reuse rule and the idle focus rule; README: take_focus and config.toml.bad | check-docs.py stale (24 h reuse), retry | a893bd3 |
| r3-RF-11 | fixed-doc | feat-synthesis phase 9: table from ES-DE and libretro info; Playnite question in final-round decisions | no automatic test (documentation only); links checked by check-docs.py (links) | 0d071e5 |
| r3-RF-16 | fixed-doc | feat-theme-media: libmpv via ffmpeg decided, audio path for duck and on; PLAN risks row | no automatic test (documentation only); links checked by check-docs.py (links) | 0d071e5 |
| r3-RF-17 | fixed-doc | PLAN and feat-synthesis: Steam achievements one extension in phase 5; phase 12 adds the rest | no automatic test (documentation only); links checked by check-docs.py (links) | a893bd3 |
| r3-RF-18 | fixed-doc | feat-emulation: 1.22.2 command set, all-interface socket, known gap until phase 11 (reviewer's claim, not re-run); round 2: the older command list and the two security bullets that said LOAD_CORE is reachable and a random port helps are marked superseded in place | no automatic test (documentation only); links checked by check-docs.py (links) | 0d071e5, round 2 (see git log, "h3 docs: check-docs in make check") |
| r3-RM-10 | deferred (phase 5) | meta-synthesis: modes shown by default, store features behind a second line; check against pictures in phase 5 (round 2: fixed-doc, see r2-docs.md) | none: design recorded, built in the named phase; links checked by check-docs.py (links) | 0d071e5 |
| r3-RM-11 | deferred (phase 5) | meta-synthesis: contact value is a project URL, test the UA once; client is phase 5 (round 2: fixed-doc, see r2-docs.md) | none: design recorded, built in the named phase; links checked by check-docs.py (links) | 0d071e5 |
| r3-RM-12 | deferred (phase 5) | meta-synthesis wording fixed now (install size only, prefix second); field built in phase 5 (round 2: fixed-doc, see r2-docs.md) | none: design recorded, built in the named phase; links checked by check-docs.py (links) | 0d071e5 |
| r3-RM-6 | fixed-doc | meta-synthesis bindings marked superseded by the spec pad map | no automatic test (documentation only); links checked by check-docs.py (links) | 0d071e5 |
| r3-RM-8 | deferred (phase 4) | meta-synthesis and PLAN phase 4: every user category name kept in state.db; built in phase 4 (round 2: fixed-doc, see r2-docs.md) | none: design recorded, built in the named phase; links checked by check-docs.py (links) | 0d071e5 |
| r3-RM-9 | deferred (phase 5) | meta-synthesis: tier plus count, score in tooltip; asked in the final round; built in phase 5 | none: design recorded, built in the named phase; links checked by check-docs.py (links) | 0d071e5 |
| r3-RT-14 | fixed-doc | easing wording in theme-synthesis (section 8 as well, round 2) and phase3-spec 3.6 (no such sentence exists in docs/themes) | check-docs.py stale (easing curves must be literals); first checked in the 1.19.0 compiler source (Type::Easing) | 0d071e5, round 2 (see git log, "h3 docs: check-docs in make check") |
| r3-RT-15 | fixed-doc | theme-xbox360: bow as an opaque overlay above a rectangular clipped trailer | no automatic test (documentation only); links checked by check-docs.py (links) | 0d071e5 |
| r3-RT-16 | fixed-doc | console-spec-switch: numbers labelled, extraction rule | no automatic test (documentation only); links checked by check-docs.py (links) | 0d071e5 |
| r3-UL-5 | fixed-doc | phase2-spec section 2 idle rule and limits and what focus.sh checks; README take-focus text | check-docs.py stale (old guard), retry | 7462598 |
| r6-SE-12 | fixed-doc | phase3-spec 6.3: built-in readers use the traits, protocol proven by fakes and the example | no automatic test (documentation only); links checked by check-docs.py (links) | e92b514 |
| r6-SF-08 | already-fixed | M0 passed; K3 and K4 are in 3e41f80; stale note in spec section 8 corrected | K3 and K4 verified by reading README key table and themes/base/screens/osk.slint | e92b514 |
| r6-SF-14 | fixed-doc | phase3-spec 10.2 and final-round 5.1: what M0 measured, thresholds fixed now, first live item T-1 | no automatic test (documentation only); links checked by check-docs.py (links) | e92b514 |
| r6-SF-16 | fixed-doc | phase3-spec section 11 and final-round 5.2: safe-mode paths with safe defaults | no automatic test (documentation only); links checked by check-docs.py (links) | e92b514 |
| r6-ST-17 | fixed-doc | phase3-spec 3.9 (watch_paths needs the internal token), 9.2 item 9 (ElementHandle), easing; docs/themes has no such text | checked once in the 1.19.0 sources (watch_paths takes the internal token; ElementHandle needs debug info) | e92b514 |
| r7-PC-10 | fixed-doc | PLAN 'Decisions and defaults' table with cost to change | check-docs.py must (Decisions and defaults) | a893bd3 |
| r7-PC-11 | fixed-doc | PLAN crates section: core vs extension parts of lco-meta, cache.db, no tokio or reqwest in core | no automatic test (documentation only); links checked by check-docs.py (links) | a893bd3 |
| r7-PC-12 | fixed-doc | PLAN final-round list is the union, pad takeover first, LaunchBox admin contact is the user's, early | no automatic test (documentation only); links checked by check-docs.py (links) | a893bd3 |
| r7-PC-3 | fixed-doc | PLAN phase 14 row in the user's wording with the five signals | no automatic test (documentation only); links checked by check-docs.py (links) | a893bd3 |
| r7-PC-7 | fixed-doc | PLAN 'What may still change'; no phase 15 freeze | check-docs.py stale (frozen), must (What may still change) | a893bd3 |
| r7-PT-10 | fixed-doc | PLAN appendix B: pad modes tested and untested | no automatic test (documentation only); links checked by check-docs.py (links) | a893bd3 |
| r7-PT-11 | fixed-doc | PLAN appendix B: interpreter sentence split | no automatic test (documentation only); links checked by check-docs.py (links) | a893bd3 |
| r7-PT-12 | fixed-doc | PLAN: program size, memory, idle CPU numbers | check-docs.py stale (30 MB, idle redraws) | a893bd3 |
| r7-PT-13 | fixed-doc | PLAN phase 5 row: review the games no enabled source matched | check-docs.py stale (4 games) | a893bd3 |
| r7-PT-3 | fixed-doc | docs/final-round.md: one table of decisions and one of live tests | no automatic test (documentation only); links checked by check-docs.py (links) | afcc678 |
| r7-PT-4 | fixed-doc | PLAN risk table and ask list; final-round risk column | no automatic test (documentation only); links checked by check-docs.py (links) | afcc678 |
| r7-PT-8 | fixed-doc | PLAN: 11b and 11c listed outside the total, user confirms (Q-6) | no automatic test (documentation only); links checked by check-docs.py (links) | a893bd3 |
| p3-api-15 | fixed-doc | phase3-spec 5.10: pause layer, overlay gap, reserved [overlay] table and token export | no automatic test (documentation only); links checked by check-docs.py (links) | 60441db |
| X-PLAN | fixed-doc | PLAN rewritten line by line against the requests; Decisions and defaults section | check-docs.py must (Decisions and defaults) | a893bd3 |
| X-FINAL-ROUND | fixed-doc | docs/final-round.md written | check-docs.py ledger | afcc678 |
| TS-8 | not-done | Test and perf-script finding (missing e2e steps, measure.sh prints whole ticks); no document makes the claim. The tests area owns it | none: not a document change | - |
| UV-3 | not-done | Colour literals in the classic preset (glow, library fade, scrims) are code in lco-ui and themes/base; the ui area owns it. No document describes them | none: not a document change | - |
| UV-4 | not-done | Mid-word break of long card titles is a layout limit in the card component (ui area); no document change | none: not a document change | - |
| UV-5 | not-done | Text sizes under the 1/50 floor are code (ui area); the lint that would catch them is the phase 6 conformance work (see r3-RT-12) | none: not a document change | - |
| UV-7 | not-done | Layout for windows narrower than 16:9 is code (ui area); no document change | none: not a document change | - |
| UV-9 | not-done | The inert Running (Steam) button look is code (ui area); no document change | none: not a document change | - |
| UV-10 | not-done | Hint-bar elision is code (ui area); no document change | none: not a document change | - |
| r10-AH-9 | fixed-doc | phase3-spec 5.7: the interpreter fills missing fields (`fill_missing_struct_fields`), the mirror path is `crates/lco-ui/src/api/mirror.rs`. The coarse `kind_of` in the mirror test (element and struct names are not compared) is a test change and stays with the tests area | check-docs.py must (fill_missing_struct_fields) | e92b514 |
| r10-AT-12 | deferred (phase 6) | The reusable conformance function over a theme path is built with the four console themes; spec 9.2 lists which items have no test at 3e41f80 | none: design recorded, built in the named phase | - |
| r11-ET-5 | fixed in ext-run (round 2) | Tests for spoofed prompts, id shadowing, bombs and a real phase 2 state.db were written in the ext-run area (see ext-run.md). Not a document change | none: not a document change | - |
| r12-II-8 | fixed-doc | api.md refreshed (r16-RA-5), README Layout, Install and test list (r16-RA-14, r16-RA-13), PLAN status. `--autorun` in tests/perf/measure.sh is a script, left to the tests area | check-docs.py stale (clean_env), padevent | a893bd3 |
| r16-RA-2 | fixed-doc | README (Extensions) and PLAN (decision 5, known gaps) say secret settings cannot be saved yet (no Secret Service backend, no UI switch for the file fallback); the old 'store a test key in the keyring' live step is gone. The two user-facing messages (`hub_ext.rs`, `host.rs`) still mention a switch that does not exist: code, left to the ui and ext areas | no automatic test (documentation only); links checked by check-docs.py (links) | a893bd3 |
| r16-RA-3 | fixed-doc | README Extensions: install `lco-ext` from a build tree with the console closed, it restarts the host and stops running extensions, `install.sh` does not install it | no automatic test (documentation only); links checked by check-docs.py (links) | a893bd3 |
| r16-RA-4 | fixed-doc | README Behaviour notes: what test mode does and does not touch; `--fake` starts no extension host and keeps no identity keys (`crates/lco-ui/src/main.rs`: `extensions: !fake`); `--script` runs from the XDG folders of its environment (the hidden runner points them at a fixture HOME). Reading that code is the check | reading crates/lco-ui/src/main.rs (extensions: !fake) | a893bd3 |
| r16-RA-9 | not-done | `/` starts a search with the query `/`: theme and ui code (Search.begin with an empty query). The README key table keeps `/` because that is the designed key | none: not a document change | - |
| r16-RA-12 | fixed-doc | README line 9 says the Wine, Steam and Native tabs are still built and that PLAN phase 4 removes them; the tabs themselves are ui work | no automatic test (documentation only); links checked by check-docs.py (links) | a893bd3 |
| r3-RT-1 | deferred (phase 5): host-drawn consent prompts | phase3-spec 3.3 says only what is true: a theme is trusted code with the full power of every wired callback, and the host does not gate them on real key events; consent dialogs are drawn by the theme and the host gates the answer (`Dialog.respond`). Host-drawn consent prompts are phase 5 (api.md, PLAN phase 5 row) | check-docs.py links | round 2 (see git log, "h3 docs: check-docs in make check") |
| r3-UG-1 | not-done | Overlap of the More menu with the game title: `app.slint` is gone, the new layout (`themes/base/screens/context-menu.slint`) was never reviewed by screenshot (reviewer: cannot tell). A live check item, not a document change | none: not a document change | - |
| r3-UG-2 | not-done | No caption for search results while the OSK is open: ui code | none: not a document change | - |
| r3-RT-4 | not-done | The reversal of 'Rust owns every focus index' is stated in spec 5.4 (Rust owns the layer stack, `Nav.zone` is read back). The per-layer key-routing table is not written (see r6-ST-8); it needs engine decisions | none: not a document change | - |
| r3-RF-9 | fixed (built in hardening pass 1) | state.db rolling daily copy (`StateDb::daily_backup`, 7 kept, integrity-checked, run by housekeeping), copies before a migration (3 kept), and restore of the newest valid copy before a fresh file is made. PLAN.md and final-round agree (round 2 docs). The Lutris-side backups of phase 12 (r3-RF-8) are separate | `rolling_daily_backup_is_taken_once_a_day_and_pruned` (`lco-state/tests/state.rs`) | a893bd3, round 2 |
| r3-RF-10 | not-done | Wording part is in protocol.md section 9 ('The honest limit'). Per-extension secret storage, binding grants to a manifest hash and a shadowing badge are code (ext area) | none: not a document change | - |
| r3-RT-11 | not-done | Rejecting bundled themes that fall back, and the reject-versus-fall-back wording, need engine and CI changes (themes area) (round 2: deferred (phase 6), see r2-docs.md) | none: not a document change | - |
| r3-RT-12 | deferred (phase 6) | The 20 px texts in the console specs are parameters calibrated in phase 6; the lint that enforces the 1/50 floor is part of the conformance work | none: design recorded, built in the named phase | - |
| r3-RT-13 | not-done | Worker-thread compile, `watch_paths` and `set_resource_loader` are engine code. The `watch_paths` limit is written in spec 3.9 (r6-ST-17 row) | none: not a document change | - |
| r6-SE-1 | not-done | Identity rules for reinstall, `installed=0` rows and configpath are lco-state code and spec 7.2 text; no document change was made. Needs a decision by the state area | none: not a document change | - |
| r6-SF-01 | not-done | lco-input still lacks the triggers, stick clicks and right stick (Select and `Held` exist). Code work for the input area; the key table in spec 5.4 lists the keys as designed (round 2: duplicate (r6-ST-1), see r2-docs.md) | none: not a document change | - |
| r6-ST-1 | not-done | Same as r6-SF-01: pad events for triggers, stick clicks and the right stick are not produced by lco-input; hold timers for Select+Start and B exist in `panic.rs` (round 2: fixed-doc, see r2-docs.md) | none: not a document change | - |
| r6-SE-2 | not-done | Matching by fingerprint across the whole scan and a Lutris DB signature are lco-state code (state area) | none: not a document change | - |
| r6-ST-2 | not-done | The boot guard still clears 3 s after the first frame; spec 3.8 states the narrow scope. A running=true marker with a heartbeat is engine code (round 2: fixed-doc, see r2-docs.md) | none: not a document change | - |
| r6-SE-3 | not-done | Removing stale category rows on id reuse is code in categories.rs; no document change | none: not a document change | - |
| r6-ST-3 | not-done | Safe mode does not unload the running theme: `enter_safe_mode` only shows the screen. Engine code (the spec should say so once the engine decides) (round 2: fixed-doc, see r2-docs.md) | none: not a document change | - |
| r6-SE-5 | not-done | `lco-ext` opens state.db itself; the ownership rule is a code decision (ext and state areas). README says to close the console first (r16-RA-3) | none: not a document change | - |
| r6-ST-7 | not-done | Conformance case and host-side guard for default dialog buttons are code and tests, built with the phase 6 conformance function | none: not a document change | - |
| r6-ST-8 | not-done | The per-layer key-routing table is not written; it needs the engine's decisions first (see r3-RT-4) (round 2: fixed-doc, see r2-docs.md) | none: not a document change | - |
| r6-SE-11 | deferred (phase 5) | HLS trailers need a host media job (ffmpeg or libmpv); the trailer decoder is decided in phase 5 (r3-RF-16); the protocol has no clip-making step yet (round 2: fixed-doc, see r2-docs.md) | none: design recorded, built in the named phase | - |
| r6-SF-12 | not-done | The gate depends on files outside the repo and runs concurrently; a lock and a vendored focus client are tests-area work | none: not a document change | - |
| r6-SF-13 | not-done | Goldens as a separate phase 2 set, an idle-CPU gate and a K8 unit test are tests-area work; the done criteria stay as written (round 2: fixed-doc, see r2-docs.md) | none: not a document change | - |
| r6-SE-15 | fixed in ext-run (round 2) for the extension tests; rest in core | Missing tests (spoofing, consent inheritance, Lutris add_or_update fixtures, real phase 2 HOME): the extension ones are the r11-ET-5 rows of ext-run.md; the Lutris fixtures are core. Not a document change | none: not a document change | - |
| r6-SE-16 | not-done | The closed `kinds` enum is validated before `min_host`; ext area code and schema change | none: not a document change | - |
| r6-ST-16 | deferred (phase 6) | Golden budget (one process per theme, 1080p fixed, 1440p for a few screens) is decided when the four console themes exist | none: design recorded, built in the named phase | - |
| r6-SE-17 | not-done | Placeholder set and the `--` rule are documented in `docs/extensions/reference.md` (lines 191-193) but not in protocol.md section 2 and the schema; ext area | none: not a document change | - |
| r6-ST-18 | not-done | Reserving built-in theme ids is engine code (themes area) | none: not a document change | - |
| r6-ST-21 | not-done | `host.rs present()` already follows the real mechanics (wire inside the factory, focus later); the M0 acceptance check is not written. Engine and tests | none: not a document change | - |
| r8-CF-6 | fixed-doc | api.md tracker notes: Steam is decided by ancestry, not by `SteamAppId`-style variables (r16-RA-5). The `/proc/<pid>/environ` reads (wrappers every scan, group members for the UMU check) are now written in api.md; the two code comments are core-area work | check-docs.py stale (clean_env) | a893bd3 |
| r9-TH-10 | not-done | Clearing `SLINT_ENABLE_EXPERIMENTAL_FEATURES` in the Compiler and the child is code (themes area) | none: not a document change | - |
| r9-TH-11 | not-done | Either `image-default-formats` or a scan warning for formats other than png, jpg and svg is code (themes area); the spec's list of formats is unchanged (round 2: fixed-doc, see r2-docs.md) | none: not a document change | - |
| r9-TC-15 | not-done | 10.3.2 has a hidden e2e and 10.3.3 a Makefile step; a broken sample for each code of the 3.7 table is a test addition (themes and tests areas) | none: not a document change | - |

## Notes

**Decisions made here (defaults, each with its cost in PLAN.md "Decisions and defaults" and `docs/final-round.md` section 1).**
- 11b (layers, hold/tap, turbo) and 11c (gyro) are outside the 45 to 56 week total and the user confirms (Q-6). The alternative, a row with weeks in the total, would make it about 50 to 62 weeks.
- If Steam or Wine rejects the virtual pad (phase 11 spike), the overlay hotkey falls back to a keyboard shortcut with no pad takeover.
- The live check for interpreted themes is the **first** live item (T-1), with thresholds chosen now: frame time p95 at or under 4.2 ms, at most 2 missed frames in 60 s, idle CPU at or under 0.2 %, memory growth at most 20 MB after 100 swaps. No thresholds existed at M0; the spec says so.
- HowLongToBeat is opt-in; IGDB "game_time_to_beats" is the primary time-to-beat source. Trailer decoder: libmpv through ffmpeg (mpv 0.41 and ffmpeg 9 are installed; the GStreamer `isomp4` plugin is not). Decided on paper, not run.
- Sorting and "Recently played" use Steam's playtime for Steam games from phase 5 (final-round Q-11). Not decided before; chosen as the default that keeps the shown number and the order in agreement.
- `state.db` backup policy (daily copy after an integrity check, five kept, restore before "start fresh") is written as the target. The code writes only a copy before a migration (3 kept) and renames a damaged file to `.bad`; the daily copy is not built (ext-data area).
- The `backup_once` rule as built: a plain call reuses a backup younger than 24 h, but the first write of a process run, the only caller, reuses one only if younger than 1 h. The docs now say that; the old "24 h reuse" claim was wrong for the first write.
- Slint 1.19 does have `backdrop-blur` on a `Rectangle` (Skia only, costly); every "Slint has no backdrop blur" claim was corrected (round 2 found four more; `check-docs.py stale` now looks for the phrase in Markdown and Slint files). The menu still dims. The measurement is a phase 6 task.

**Things found that the docs now state but the code does not do (left for the owning area).**
- `--safe-mode` was specified (spec 3.11) but `lutris-console` has no such flag; the spec now says so (themes or ui area may add it).
- `docs/themes/theme.schema.json` has `[perf]` keys `anim_hz_cap` and "idle_pulse_stop_s" that no code reads. The specs no longer promise them; the schema file belongs to the themes area (r3-RT-7).
- The Wine, Steam and Native tabs are still built (`hub.rs` `LIBRARY_TABS`); the docs say so and PLAN phase 4 lists their removal (r16-RA-12, ui area).
- Secret settings cannot be saved: there is no Secret Service backend and no UI switch for the 0600 file; PLAN decision 5 and README say so.
- The element-level reachability check and the theme lint (`ElementHandle`) are not written; spec 9.2 item 9 says so.
- `CompilationResult::watch_paths` needs the internal token like `create_embedded`; live reload still watches whole directories (spec 3.9).

**Items checked and not changed.**
- r3-RT-14: no sentence about literal easing exists in `docs/themes/*`; only `research/themes/theme-synthesis.md` and the spec had it.
- r6-ST-17: the same for `watch_paths` and `ElementHandle` in `docs/themes`; the spec carries them. The authoring guide may want a line (themes area).
- `user-requests.md` named in the task does not exist in the support folder; `requirements.md` (R1 to R17), the end-round checklist and the decision log were used instead.

**Fates table.** `docs/final-round.md` section 6 lists all 628 ids. Every row of the docs area (131) points here and has an outcome row in this file (round 2 added the 48 that were missing); other areas' rows point to their own record. `scripts/check-docs.py` (fates) fails when a pointer has no outcome row in a record that is present. The integrator replaces those pointers with the outcome word when it merges the records (it can regenerate the table from `LEDGER.json` and the records).

**Live checks needed** (all in `docs/final-round.md` section 2): T-1 frame cost on DP-2, T-3 pad buttons in both modes, T-5 safe-mode escape with only the pad, T-6 theme switch and revert, T-8 cold launch, T-9 Stop on PES 2021, T-10 focus return, T-11 Guide with Steam, T-28 real power actions. Claims in the docs about the real desktop (idle focus rule on the real Plasma desktop, 0.8 % idle CPU) are from the phase 1 live check or untested, and say so.

**Files outside the docs area touched:** `contracts/README.md` (status note, r3-RT-6), `scripts/check-docs.py` (new, the docs check), `Makefile` (round 2: target `check-docs`, and `check`, so `check-all`, depends on it), `themes/lco/api.slint` and `themes/lco/widgets-media.slint` (one comment each, backdrop blur; round 2), `docs/themes/api-reference.md` (regenerated from api.slint) and `docs/themes/theme.schema.json` (a description on `perf`).

## Fix round 2 (label refix-docs-1)

Problems found by the independent verifiers of round 1. Test for all: `scripts/check-docs.py` (`make check-docs`), shown to fail on the unfixed text by running the new rules on the tree before each edit (stale rules: 4 hits for backdrop blur, 3 for the 60 fps and 30 fps caps, 1 for the easing sentence; fates: 48 pointers without an outcome; paths: 3 missing paths).

| id | outcome | what changed | test | commit |
|---|---|---|---|---|
| P1 | fixed | Makefile: target `check-docs`; `check` depends on it, so `check-all` too | `make check-docs` | round 2 (see git log, "h3 docs: check-docs in make check") |
| P2 | fixed-doc | theme-synthesis 13, console-spec-ps5, api.slint and widgets-media.slint comments (api-reference.md regenerated); check-docs stale rule | check-docs.py stale (no backdrop blur) | round 2 (see git log, "h3 docs: check-docs in make check") |
| P3 | fixed-doc | console-spec-xbox360 (no 60 fps cap), theme-synthesis 3 and 13; schema `perf` description says the keys are not read | check-docs.py stale (anim_hz_cap, caps) | round 2 (see git log, "h3 docs: check-docs in make check") |
| P4 | fixed-doc | theme-synthesis 8: the easing pair is a design choice | check-docs.py stale (easing curves must be literals) | round 2 (see git log, "h3 docs: check-docs in make check") |
| P5 | fixed-doc | 48 outcome rows added above (the ids with a pointer and no row); check-docs fates | check-docs.py fates | round 2 (see git log, "h3 docs: check-docs in make check") |
| P6 | fixed-doc | feat-emulation old bullets marked superseded in place; meta-synthesis Video section marked superseded by libmpv | no automatic test (documentation only) | round 2 (see git log, "h3 docs: check-docs in make check") |
| NEW-fate-pointers-dangling | fixed-doc | same 48 rows as P5 (the verifier counted 46, the script finds 48); final-round section 6 text and the Fates note corrected | check-docs.py fates | round 2 (see git log, "h3 docs: check-docs in make check") |
| NEW-check-docs-ledger-silent-skip | fixed | `ledger: skipped (...)` is printed when LEDGER.json is missing, `$LCO_LEDGER` overrides the path; links check also checks `#anchor`s against the headings of the target file. Links inside fenced code blocks are still skipped (they are examples) | check-docs.py (run once with LCO_LEDGER pointing at a missing file: prints the skip line) | round 2 (see git log, "h3 docs: check-docs in make check") |
| r16-RA-13 | fixed-doc | README Install says --purge also deletes theme and extension settings, `ui.toml` and `config.toml` | reading against scripts/uninstall.sh | round 2 (see git log, "h3 docs: check-docs in make check") |
| r3-RF-1 | fixed-doc | the three paths marked planned or not written (phase3-spec 9.5 and widgets table, contracts/README.md); check-docs `paths` check added | check-docs.py paths | round 2 (see git log, "h3 docs: check-docs in make check") |

Other documents changed in this round: `docs/phase3-spec.md` 3.3 (themes are trusted code with every wired callback, r3-RT-1), `docs/api.md` (what the tracker reads from `/proc/<pid>/environ`, r8-CF-6).

## Fix round 3 (label refix-docs-2)

| id | outcome | what changed | test | commit |
|---|---|---|---|---|
| P2 | fixed-doc | theme-synthesis line 101 rewritten (Skia only, costly, pre-blurred image is the default); correction banners and `[WRONG: ...]` marks on theme-slint-runtime and theme-ps5; stale rule widened to "backdrop blur is not available", "backdrop blur does not", "no backdrop-blur" | check-docs.py stale (fails on the old text: it flagged theme-slint-runtime:154 before the mark) | h3 docs: backdrop blur leftovers, ambient rule |
| P3 | fixed-doc | ambient motion rule (finite or stops on the phase 6 idle flag; the 30 s idle stop is not implemented) added to console-spec-ps4, ps5, switch, xbox360; `must` check in check-docs.py | check-docs.py must (idle flag), fails with the research edits stashed | same |

## Fix round 4 (label refix-docs-3)

| id | outcome | what changed | test | commit |
|---|---|---|---|---|
| P3-leftover | fixed-doc | `[dropped: ...]` markers on both 30 s idle promises in theme-switch.md (lines 31 and 99) and in the Switch spec body; check-docs.py stale rule flags "30 s idle" / "after 30 s" unless the line says dropped, not implemented or not read | check-docs.py stale; with the research edits stashed it flags theme-switch.md and console-spec-switch.md | h3 docs: ambient markers, looser backdrop rule |
| P2-regex-gap | fixed | the backdrop rule is now a function: a negation (no, missing, lacks, without, unsupported, not available/supported, does not) within a few words of "backdrop blur", in either order. The exemption is narrowed: only a match with "software" in the 120 characters before it, or a `[wrong: see correction` mark | check-docs.py stale; checked by hand on 8 sentences, including "Backdrop blur is missing in Slint." (flagged) and "The software renderer has no backdrop blur." (not flagged) | same |
| P3-nit | fixed-doc | stray comma removed in console-spec-ps4, ps5, xbox360; inline `[not implemented: ...]` markers next to the ps4 wave drift and ring pulse and the xbox360 swirl loop; inline `[dropped: ...]` next to the Switch pulse | check-docs.py must (idle flag) | same |
