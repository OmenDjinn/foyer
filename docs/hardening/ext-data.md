> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Hardening: extension data (area ext-data)

Phase 3 hardening pass, area `ext-data`: metadata merge and source priority, cache and offline
behaviour, value age, media, registries, consent records, secrets, permission data. Round 1.

Commits are on branch `h3-ext-data`, titled `h3 ext-data: ...`. Commit ids below are the short ids of
the group commit that holds the change (`git log --oneline` on the branch).

| id | outcome | what changed | test | commit |
|---|---|---|---|---|
| r5-ES-1 | fixed | `lco.` ids refused for user folders (dev folders may use them); consent is bound to the id and the origin (it is part of the stored hash); the consent screen has `origin` and `replaces_bundled` and a "Replaces the extension that ships with the app" line | install.rs: `the_lco_prefix_is_for_shipped_extensions_only`, `a_user_folder_replacing_a_bundled_one_does_not_inherit_consent_or_keys` | f64d3b8 |
| r3-RF-10 | fixed | a user folder with a shipped id gets no consent and no keys of the shipped one (keys stored as `<id>@user`), shows the badge line | install.rs: `a_user_folder_replacing_a_bundled_one_does_not_inherit_consent_or_keys` | f64d3b8 |
| r17-XS-1 | fixed | `consent_hash` covers permissions, the whole `[run]` table, the secret flag, setting keys and types, id, origin and (user folders) a hash of every file; stored as `v2:<manifest>:<content>`; an update that changes any file asks again | manifest.rs: `consent_covers_run_secrets_origin_and_folder_content`; install.rs: `changing_the_command_script_env_or_settings_asks_again`, and the update/watch tests now expect a new consent | f64d3b8 |
| r5-ES-2 | fixed | at spawn the manifest is read again from disk and compared (with the folder content) before the program starts; mismatch withdraws consent; protocol says the four host-enforced permissions are consent-level | install.rs: `a_file_changed_after_the_scan_is_caught_when_the_program_starts` | f64d3b8 |
| r17-XS-2 | fixed | always a "not sandboxed" line for an extension with a program; network and events are Medium; at most 12 lines of 200 characters; name, author and summary capped | manifest.rs: `consent_hash_is_stable_and_changes_with_any_permission` (updated), `consent_lines_are_honest_and_bounded` | f64d3b8 |
| r5-ES-7 | fixed | events with network: "can learn which games you play and when, and send that to <hosts>"; `host.paths` needs an `fs_read` entry | manifest.rs: `consent_lines_are_honest_and_bounded`; broker.rs: `paths_only_return_what_the_host_knows` | f64d3b8, 52bc37e |
| r5-EP-18 | fixed | the consent screen lists the sites `open_url` actions open; protocol says `$STEAM_LIBRARIES` does not exist in 1.0 (phase 8) | manifest.rs: `consent_lines_are_honest_and_bounded` | f64d3b8 |
| r4-SD-10 | fixed (ids), wrong (host-owned fields) | schema `not enum` for ext id and both `source_id`s (user, lutris, core, disk-size, app, host, lco). The "refuse playtime / last_played / disk_size from extensions" half is **not** done: protocol section 2 lets an extension return core ids, and the Steam local extension (phase 8) must supply playtime; priority (Lutris 100) decides today | manifest.rs: `wide_network_entries_odd_ids_and_bad_paths_are_errors` | d1ade12 |
| r4-SD-9 | fixed | network entries need two labels and may not be IP numbers, localhost, local names, `*.com`-style or public-suffix wildcards (schema `not` + rule); fs paths must be absolute or start with a known `$VAR/`, no `/`, bare `$HOME`, `..`; schema `relPath` is relative only | manifest.rs: `wide_network_entries_odd_ids_and_bad_paths_are_errors` | d1ade12 |
| r5-ES-8 | fixed | wide entries refused (and High in the consent line if one ever got through); the broker refuses IP number hosts; the real transport resolves through a resolver that drops loopback, private, link-local, CGNAT and unique-local addresses (a name that only resolves to those fails) | broker.rs: `ip_addresses_and_private_names_are_refused` (resolver check uses the real transport on `localhost`), manifest test above | 52bc37e |
| r11-EB-1 | fixed | reserved `source_id`s refused in the manifest and again in `library_refresh`; library `source_id` unique across extensions | data.rs: `a_library_source_cannot_be_lutris_and_source_ids_are_unique` (real Lutris identity row stays active) | d1ade12 |
| r5-EP-17 | partly | unique and reserved `source_id` at discovery; `ExtHost::source_order` / `set_source_order` store the user's order in `state.db` (kv). Partly: source-id uniqueness and order storage are done; the other columns and tables the finding names (achievements summary replacement, theme fields) are not done here and nothing reads the stored order yet (see Round 2) | data.rs: `a_library_source_cannot_be_lutris_and_source_ids_are_unique`, `the_source_order_is_saved` | d1ade12 |
| r11-SS-5 | fixed | `store_library` takes the state lock one short step at a time: identity scan, then 500 records per transaction (new `StateDb::upsert_library_records`), then the missing marks; per-source caps (below). Touches `lco-state/src/ext.rs` (additive) | data.rs: `a_library_is_capped_per_source_and_nothing_is_saved_past_the_cap` (cap path); chunking tested in round 2 | d1ade12 |
| r11-SS-6 | fixed | an empty complete listing while games are saved is a failed scan; `{"error": "..."}` is the "could not read" answer | data.rs: `an_empty_complete_listing_or_an_error_never_marks_saved_games_missing` | d1ade12 |
| r5-EP-14 | fixed | `complete` derived from `next_cursor` when left out; `complete: true` with a `next_cursor` is an error; empty-complete and error paths as above; protocol library.list updated | same test | d1ade12 |
| r5-ES-9 | fixed | per source 20,000 games and 64 MiB per scan, `library_record` trimmed to 40,000 rows (missing longest first), media 512 MiB per extension with least-recently-used eviction and 2 GiB total, no SVG (test), toast burst of 5 then one per 2 s | data.rs: `a_library_is_capped...`, `a_toast_flood_is_cut_to_a_burst`; metadata.rs: `media_is_evicted_by_last_use_and_orphans_are_deleted`; media unit test `svg_and_html_are_never_media` | d1ade12, 2bd67aa |
| r11-EP-6 (toast part) | fixed | see r5-ES-9 | `a_toast_flood_is_cut_to_a_burst` | 2bd67aa |
| r11-EB-6 | fixed | `host.http` ttl clamped to 1 s..30 days; per extension 500 rows and 32 MiB in `http_cache`, oldest first; one answer over 8 MiB is not cached | metadata.rs: `brokered_http_is_capped_in_rows_and_bytes_oldest_first`; broker.rs: `an_extension_cannot_pick_an_endless_http_ttl` | 2bd67aa, 52bc37e |
| r11-EH-17 | fixed | `clamp_ttl` (1 s..1 year) and `saturating_add` in `put_ok`, `put_absent`, private cache, manifest ttl cast, metadata answers | metadata.rs: `ttls_are_clamped_and_cannot_overflow` (i64::MAX, i64::MIN, end-of-time clock) | 2bd67aa |
| r4-SD-6 | fixed | a saved answer is shown as stale for up to a year while the source cannot refresh it (it used to vanish after 30 days); `last_attempt` column and `last_error()`; a cache file with another schema number is migrated (rows copied) instead of dropped; orphan media files deleted | metadata.rs: `saved_answers_outlive_the_old_window_while_the_source_is_down`, `an_old_cache_file_is_migrated_not_dropped`, `media_is_evicted...` | 2bd67aa |
| r11-ED-11 | fixed | `ExtHost::housekeeping` (prune rows, media by `last_used` to the caps, orphan files) runs at start (own thread) and every 24 h from the reaper; `saved_media` touches `last_used` | metadata.rs: `media_is_evicted_by_last_use_and_orphans_are_deleted`; data.rs: `housekeeping_deletes_media_nothing_refers_to` | 2bd67aa, a5c4881 |
| r5-ES-10 | fixed | `#EXTM3U` removed from sniff and validate; HLS refused with a message; protocol 8.3 updated | media.rs unit: `a_playlist_is_refused_for_a_trailer` | 2bd67aa |
| r11-ED-12 | fixed | bounded mp4 box walk (ftyp first, every box inside the file, moov) and webm probe (EBML doctype, segment fits, tracks) | media.rs unit: `an_mp4_must_be_whole`, `a_webm_must_have_a_header_a_segment_and_tracks` | 2bd67aa |
| r6-SE-11 | fixed-doc | protocol 8.3: trailers that arrive as segments come with the phase 5 media job (segment fetch or ffmpeg remux). `docs/phase3-spec.md` 6.3 and the Steam store row 432 are the docs area's: text in doc_notes | none (doc) | a5c4881 |
| r5-EP-16 | deferred (phase 5) | protocol 8.3 says the role list stays closed and `duration`, `variant`, "absent media" come with phase 5 | none (doc) | a5c4881 |
| r11-ED-2 | fixed | Lutris and disk-size sources negative-cache for 30 s; `game.stopped` drops their "not found" rows and expires their good ones | metadata.rs: `a_local_source_that_had_nothing_is_asked_again_soon`; data.rs: `a_game_that_just_stopped_shows_its_new_playtime_at_once` | 2bd67aa |
| r11-ED-3 | fixed | an answer with nothing usable keeps a good saved value (stale, error noted); with none saved it is "not found" | metadata.rs: `an_empty_or_all_invalid_answer_never_replaces_a_good_one` | 2bd67aa |
| r11-ED-4 | fixed | the cache is read before `available()`; an extension that is off shows its saved value as stale ("the extension is off") and is not asked | metadata.rs: `a_source_that_is_off_still_shows_what_it_saved` (a crash-looped extension is `available() == false` the same way) | 2bd67aa |
| r11-ED-5 | fixed | `set_setting` expires the saved answers (kept for stale display, "not found" rows dropped) instead of deleting | metadata.rs: `settings_expire_answers_but_keep_them_for_display`; data.rs: `a_setting_change_keeps_the_old_answers_for_offline_display` | 2bd67aa |
| r11-ED-6 | fixed | `fetched_at` through `get_aged`, `Candidate`, `Merged`; the details provenance reads "ProtonDB, 3 days ago" (`as_of` stays the source's claim). Touches `lco-ui/src/hub_ext.rs` (provenance string only; the Slint `Field` already has `provenance`) | metadata.rs: `values_know_when_they_were_fetched` | 2bd67aa, a5c4881 |
| r11-ED-7 | fixed | the kind of a registry field is the registry's; a differing `kind` is ignored; only `x.<ext>.*` fields (registered from `[[field]]`) have their own | metadata.rs: `a_source_cannot_relabel_a_core_field` | 2bd67aa |
| r11-ED-8 | fixed | `merge::coerce_override` turns the user's text or number into the field's kind (lists split, numbers parsed, bools read); invalid ones are ignored | data.rs: `a_users_own_list_and_number_values_display_as_typed` | 2bd67aa |
| r11-ED-9 | fixed | sources not wanting yet are asked again after each pass that learned an id; media sorted by priority afterwards | metadata.rs: `an_id_producer_runs_before_a_consumer_that_ranks_above_it` (ProtonDB 50, matcher 20) | 2bd67aa |
| r11-ED-10 | fixed | the request hash includes the values of the ids in the source's `match` list; ids from a source need a name in `[metadata] ids`, a valid name and a value of at most 128 characters | metadata.rs: `only_declared_well_formed_ids_are_taken_and_a_changed_id_asks_again` | 2bd67aa |
| r5-EP-13 | fixed | same as r11-ED-10 (`[metadata] ids` is the namespace list; new schema key); the user pin is phase 5 (the matcher) | same test | 2bd67aa |
| r5-EP-1 | fixed | `host.http` returns `fetched_at` and `age_s`; serving a stale copy is counted; `fetch` sees it and the answer is stored with an expiry in the past (stale, asked again next time) and shown as stale; protocol documents `as_of` copying | broker.rs: `http_answers_carry_their_age_and_a_stale_copy_is_noted`; metadata.rs: `an_answer_built_from_an_old_web_copy_is_shown_but_asked_again` | 2bd67aa, 52bc37e |
| r5-EP-9 | deferred (phase 5) | protocol 11.4 states the limit: merge is plain priority, Lutris is the only playtime source | none (doc) | a5c4881 |
| r11-ED-13 | fixed | `last_played` is formatted with `localtime_r` | metadata.rs unit: `last_played_uses_the_local_zone` (TZ UTC-14 and UTC+10 around 23:30 UTC); data.rs builtin test compares with `date` | 2bd67aa |
| r16-RA-2 | fixed | a switch "Store keys in a private file" (default off) on the settings page of an extension with a secret; the messages in `host.rs` and the settings page say what really happens; the example extension's help text corrected. The Secret Service backend came in round 2 (X-SECRETS). `PLAN.md` lines 33, 54, 77 are the docs area's: text in doc_notes | data.rs: `secrets_need_secure_storage_or_the_private_file_and_never_leak` (new message) | a5c4881 |
| X-SECRETS | fixed (round 2) | the Secret Service backend is written, see Round 2. Done in round 1: the explicit per-extension-visible fallback switch (default off, 0600 file in a 0700 folder), the page says where keys go, keys are stored per origin (`<id>@user`), existing tests that no secret reaches logs, caches or `initialize` | existing data.rs secret tests | a5c4881 |

## Notes

Decisions and defaults

* Consent value is `v2:<manifest hash>:<content hash>`. Content is hashed only for user-folder
  extensions; shipped ones change with the app, dev folders (`$LCO_EXTENSIONS_DIR`) change constantly.
  Old stored hashes do not match, so every enabled user extension asks once after this change.
* An update of a user extension that changes any file now asks again (tests changed accordingly:
  `install_update_remove_reinstall...`, `the_folder_watch...`).
* Keys of a non-shipped folder are stored as `<id>@user` (`<id>@dev` for dev folders); shipped
  extensions keep `<id>`. Keys saved earlier in `secrets/<id>.toml` by a user extension are no longer
  found (nothing could be saved before, so none exist on a real install).
* `KEEP_MAX_S` (one year) replaces "30 days then gone" for good answers; the 30-day figure stays as
  `stale_until` in the row but is no longer what decides.
* Limits chosen: 20,000 games / 64 MiB per scan, 40,000 stored records per source, 500 http rows and
  32 MiB per extension, 50,000 answers per extension, 512 MiB media per extension, 2 GiB total, toast
  burst 5 then 0.5/s.
* `library.list` may return `{"error": "..."}`; new, documented.
* Extra schema keys: `[metadata] ids`, `[metadata] match` also accepts any valid id name.
* Tests changed because of new behaviour: `tests/install.rs` (update asks again), `tests/data.rs` (secret
  namespace, date in local zone, message, `ids` in a manifest). The fake extension
  (`extensions/tests/fake/main.py`) got a `raw` library answer and a `flood` action.
* Touched other areas: `crates/lco-state/src/ext.rs` (three additive methods), `crates/lco-ui/src/hub_ext.rs`
  (keys switch, location text, provenance age), `extensions/examples/hello-metadata/extension.toml` (help
  text), `docs/extensions/*`.

Flaky test seen

* `tests/data.rs::game_stopped_is_reliable_across_a_crash_and_a_disabled_period` fails now and then
  (`wait_until(!is_running)` after the extension dies on purpose) when the machine is busy. It also
  fails at 3e41f80 (1 of 8 runs of `cargo test -p lco-ext --test data`); with more tests in the same
  binary it shows more often. `lifecycle::crash_loop_follows_the_backoff_schedule...` did the same once
  at 3e41f80. Not changed here (ext-run area).

Live checks for docs/final-round.md

* Save a real key with the user's own keyring (KWallet: the first save asks to unlock it), and check
  the file fallback: switch on "Store keys in a private file", type a key, see `~/.config/lutris-console/secrets/<id>.toml` mode 600.
* Open the consent screen of a user extension that replaces a bundled one and check the "Replaces" line
  reads well on the pad (12 lines at most).
* With the network off, open details of a game that has ProtonDB data: values show "ProtonDB, N days ago"
  with the stale mark.
* A real trailer: only mp4 and webm are accepted (HLS comes with phase 5).

## Round 2 (verifier findings)

| id | outcome | what changed | test | commit |
|---|---|---|---|---|
| r17-XS-2, r5-ES-1 | fixed | `consent::lines_reserving`: the "not sandboxed", secret-key and (via `screen_for`) "Replaces" lines are never cut; the permission lines make room and end with "and N more permissions"; the 12-line cap holds after the "Replaces" line | manifest.rs: `many_permissions_never_push_out_the_sandbox_line_or_the_replaces_line` (20 `fs_write`, with and without `replaces_bundled`, plus a secret setting); fails on the old code | this round |
| X-SECRETS | fixed | new `secret_service.rs` (zbus, plain session, one item per extension and key, unlock prompt, names cached by a background thread so `info` never waits on the bus); the app uses it unless in test mode (`BuildOpts.real_keyring`); messages and docs say "no system keyring was found" | secret_service.rs: save, read, replace, list, delete, restart, locked wallet with prompt, no service, and the host keeping `t.sec@user` keys; stand-in service on a private `dbus-daemon`. Mutations (replace flag, unlock) fail it | this round |
| r5-EP-13, r11-ED-10 | fixed (test) | the test now returns a well-formed, undeclared `igdb_id` the game does not have and a later source that matches on it; both `provides` checks removed makes it fail | metadata.rs: `only_declared_well_formed_ids_...` | this round |
| r11-ED-13 | fixed (test) | the builtin test runs at `TZ=UTC-14` with 23:30 UTC; `iso_date` in `LutrisSource` makes it fail | data.rs: `builtin_sources_use_the_same_trait_merge_and_cache` | this round |
| r11-ED-11 (tests) | fixed | row pruning, `last_used` touch, and (below) the grace period are tested; removing `cache.prune` or `media_touch` fails them | data.rs: `housekeeping_prunes_expired_rows_and_year_old_answers`; media.rs: `showing_a_saved_file_marks_it_as_used` | this round |
| r11-ED-11 (race) | fixed | `prune_media` leaves a file or `.tmp` nothing refers to alone until it is 10 minutes old (`MEDIA_ORPHAN_GRACE_S`) | data.rs: `housekeeping_deletes_media_nothing_refers_to` (fresh file and fresh `.tmp` survive); metadata.rs media test | this round |
| r5-ES-9 | fixed | `HostConfig.media_ext_max_bytes` and `media_total_max_bytes` (defaults 512 MiB, 2 GiB) are what `fetch_media` and `housekeeping` use | media.rs: `the_per_extension_media_cap_is_applied_when_a_file_is_stored`, `the_total_media_cap_is_applied_by_housekeeping`; both fail with the caps at `i64::MAX` | this round |
| r11-SS-5 | fixed | the identity scan was one long lock hold (about 70 percent of a 10,000 record store). It is now read and planned (`identity::scan_plan`), then written in chunks (`identity::apply_ops`, 500 per transaction) with a 1 ms pause so the UI thread gets its turn | data.rs: `storing_a_big_library_lets_other_threads_use_the_state_between_chunks` (longest wait under half the store; fails with one chunk) | this round |
| r5-EP-17 | partly | marked partly (see the row above). Not done: the achievements-summary replacement by a second achievements extension, theme fields, and anything that reads `source_order` (phase 4, the library sources screen) | none | |
| r11-ED-11 / r5-ES-2 | fixed | `ensure_running` reads the manifest and hashes the folder with `e.rt` released and checks the state again after; `content_hash` opens regular files only (a FIFO, socket or device counts by name) | manifest.rs: `a_fifo_in_an_extension_folder_does_not_hang_the_content_hash` (fails with a 10 s timeout on the old code). The lock release has no test of its own: nothing in the fake extension can make the read slow | this round |
| r11-SS-6 | fixed | `{"games": [], "complete": true, "verified_empty": true}` is accepted while games are saved; they go missing after two scans; protocol.md says so | data.rs: `an_empty_complete_listing_or_an_error_...` | this round |
| r11-ED-3 | fixed | after a failed or empty refresh of a stale row the source is not asked again for 30 s to 5 min (its `negative_ttl_s`, clamped); a setting change or `game.stopped` clears the wait. The stale-http path keeps asking at the next look on purpose | metadata.rs: `a_stale_value_is_not_asked_for_again_right_after_a_failed_or_empty_try`; data.rs cached-values test now expects the hold | this round |
| r11-ED-6 | fixed-doc, tested | extension values already show "Name, N days ago". Lutris's own fields are read live from its database by the hub, not through the host, so they have no fetch time and show "Lutris, live"; protocol.md says so. New e2e check `expect fieldsrc` | tests/e2e/extensions.sh (`expect fieldsrc x.<id>.note Hello Metadata,` and `playtime Lutris`) | this round |
| r16-RA-2 | fixed | the settings page footer shows where keys go (the row's own help is not drawn under a toggle; that is the form widget, not this area). The footer no longer sits under a toast in the new screenshot. New e2e steps flip the switch on and off and expect `ext keys in file true/false` | tests/e2e/extensions.sh (`ext-settings-keys.png`) | this round |
| NEW-stale-http-counter | fixed (narrowed) | `metadata.get` calls of one extension run one at a time, and only stale copies handed out during that call mark its answer (`begin_stale_watch` / `end_stale_watch`). Left: another kind of call of the same extension (an action, a library refresh) that overlaps a `metadata.get` can still mark it; the cost is one extra fetch | broker.rs: `a_stale_copy_marks_only_the_call_being_watched` | this round |
| NEW-cache-across-origin | fixed | `cache.db` records the origin per extension id (`ext_origin`); when it changes at a scan, saved answers, brokered HTTP, `host.cache` and media references of that id are dropped. A withdrawn-consent or off extension still shows what it saved in a consented run of the same origin (documented in protocol.md 11) | install.rs: `saved_answers_do_not_cross_from_one_origin_to_another` | this round |
| NEW-doc-reserved-sources | fixed | `RESERVED_SOURCES` has all seven names; a test compares it with the schema's `reservedId` | manifest.rs: `the_runtime_reserved_source_list_is_the_schemas` | this round |

Round 2 notes

* `lco-ext` now depends on `zbus`, `tokio` (both already in the workspace) and `futures-lite` 2.6.1 (already in `Cargo.lock`).
* `lco-state/src/identity.rs`: `scan` is now `scan_plan` plus `apply_ops` (same behaviour, two halves).
* The origin record is created at the first scan without dropping anything, so a cache that predates it keeps its data.
* A stale value after a failed refresh now waits up to 5 minutes before the source is asked again, so a source that comes back shows fresh data at the next look after that, or at once after a settings change.
* Doc changes: protocol.md (secrets, `verified_empty`, retry wait, origin and serial `metadata.get`, provenance of Lutris fields, consent lines and the start check), sdk-guide.md, reference.md, README.md (the extensions paragraph).

## Round 3 (verifier findings)

| id | outcome | what changed | test | commit |
|---|---|---|---|---|
| r16-RA-2 | fixed | the dead `annotate` call under the toggle is gone (a toggle row draws no help line); the footer (`keys_location()`) now carries the "mode 0600, one per extension" sentence | data.rs: `secrets_need_secure_storage_or_the_private_file_and_never_leak` checks the footer text (fails without "mode 0600") | this round |
| X-SECRETS-doc | fixed | `secrets.rs` header lists `SecretServiceStore` | none (comment) | this round |
| X-SECRETS-ui-wait | fixed | `available()` and `keys()` answer from the cache and never wait; only `get` and `set` (which talk to the bus anyway) wait for the first load; `set` asks the bus again when the first load found nothing, so a keyring that starts later works | secret_service.rs tests: `availability_and_key_names_never_wait_on_a_bus_that_does_not_answer` (a mute bus; fails when `available` waits), `a_keyring_that_starts_later_is_found_when_a_key_is_saved` | this round |
| r5-ES-2 | fixed (test) | the lock release has its own test now: a 4000-file, 62 MiB extension folder makes the start check slow (about 0.85 s here); `info()` is polled during the start and must never wait more than a third of that | install.rs: `info_answers_while_a_start_reads_a_big_extension_folder`; holding the lock across `check_installed` makes it fail (info waited 869 ms) | this round |
| NEW-stale-http-counter | fixed (tested), residual documented | new test for the serialization of `metadata.get` (fails with the lock removed). The watch cannot be scoped by a per-request token: `host.http` carries no call id, and adding one is a protocol change. The residual (an overlapping action or library refresh marking a metadata answer stale) is documented in protocol.md; the cost is one extra fetch | data.rs: `metadata_get_calls_of_one_extension_run_one_at_a_time_...` | this round |
| r11-ED-6 | fixed | Lutris's own fields now show "Lutris, live" (they are read live, so they have no age to show); e2e check made exact | tests/e2e/extensions.sh `expect fieldsrc playtime Lutris, live` (the old text "Lutris" fails it) | this round |

Round 4 (verifier findings)

| id | outcome | what | test |
|---|---|---|---|
| X-SECRETS-ui-wait-save | fixed | `ext_form_changed` (lco-ui `hub_ext.rs`) runs `set_setting` for a `secret` row on a hub worker (`ExtBg::Setting`); the form is rebuilt and the toast shown when the result comes back (only if that extension's form is still open). Non-secret settings stay on the UI thread (a small file write). Module doc and protocol.md say `get`/`set` wait and where the save runs | lco-ui hub.rs: `saving_a_secret_setting_never_waits_for_the_keyring_on_the_ui_thread` (keyring that sleeps 1.5 s; fails with the old inline call: 1.5 s on the UI thread) |
