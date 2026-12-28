> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Hardening round 2: extension data (area ext-data)

Fix round 1 of the continuation run, branch `h4-ext-data` (started at 09fbdb5), commits titled
`h4 ext-data: ...`. Items come from `~/Dev/sandbox/lco-h3/r2c/items-ext-data.md`. A row's
test is the one that fails without the change (each was run against the old code or with the hunk
reverted, unless the row says otherwise). "af" in a commit column means nothing changed.

| id | outcome | what changed | test | commit |
|---|---|---|---|---|
| r2a-xd1-1 | fixed | `content_hash` reads every byte, streaming, with the read length taken from what was read. Limits 20,000 files and 512 MiB (above the install limits 5,000 and 256 MiB); past them there is no hash and `grant_consent` refuses. (fix round 2) version-control folders are hashed too, see r2a-xd1-3 | manifest.rs `the_content_hash_reads_every_byte_of_every_file` (65 MiB first file; file number 5002), `a_folder_past_the_hash_limits_cannot_be_consented_to`, and the r2a-xd1-3 test | 9457f70, this round |
| r24-BC-9 | fixed | when another origin takes an id (`bind_origin` says so), `rescan` stops the old one (if it is known) and runs the remove-style forget (settings file, cache folder and rows, data folder, kv, queued events, consent). Keys stay (they are per origin namespace). (fix round 2) this also runs at the first scan of a start (no `Ext` yet; `bind_origin` has already rewritten the row). Without an old manifest the old library rows stay until the new extension's first scan replaces them | install.rs `another_origin_taking_over_an_id_starts_from_zero` (live host) and `a_user_folder_added_while_the_app_was_closed_still_starts_from_zero` (drops the host, adds the user folder, new `ExtHost`; fails with the old `&& self.ext(..)` condition) | 9caac1d, this round |
| r2a-xd1-5-remove (refix) | fixed | The host sends level `warn` (was `warning`, shown as info). The remove callback uses `say_keep_warning`, which does not replace a live warning toast. | secret_service.rs level assert; hub_ext.rs `a_keyring_warning_is_a_failure_toast_and_the_removed_toast_does_not_hide_it` | this round |
| NEW-consent-cancel-refused-ask | fixed | `ask_host` no longer calls `ext_dialog(false)` for a refused `ExtConsent`, so the open screen keeps its hash. | hub_ext.rs `a_refused_second_consent_question_keeps_the_first_screens_hash` (fails with the old call) | this round |
| r24-SB-2 | fixed | consent value is `v3:<manifest>:<content>:<b or p>`; a sandboxed grant does not start a plain run; `v2` values ask once more; `ExtInfo.sandboxed` (the extension page already shows the sandbox line from the consent lines) | manifest.rs `consent_covers_the_action_table_and_the_sandbox_state`; install.rs `consent_given_for_a_sandboxed_run_does_not_start_a_plain_one` | 9457f70 |
| r3-RF-10 | fixed | the missing part (sandbox state in the consent record) as r24-SB-2; origin binding, badge and the "not sandboxed" text were already there (r5-ES-1, r17-XS-2) | same tests | 9457f70 |
| r5-ES-1 | already-fixed | re-checked: `a_user_folder_replacing_a_bundled_one_does_not_inherit_consent_or_keys` and the lco-prefix test pass | install.rs (existing) | af |
| r5-ES-9 | already-fixed | re-checked: caps in `library_refresh`/`store_library`, media caps, no SVG; tests pass. The total media cap now also holds right after a fetch (r2a-xd2-8) | data.rs, metadata.rs, media.rs (existing) | af |
| r10-AD-4 | fixed | `registry::core_fields()` is the table of phase3-spec 5.2 (kind, group, order; `FieldInfo.order`, `direct()`, `DIRECT_GROUPS`; extension fields order 1000+). Not done here: the Details/direct split in `themes/base/screens/details.slint`, a test-theme Details view, and the lco-ui builders/mock (`api/fields.rs`, `api/mock.rs` still say group `about`): themes and api areas, phase 5 as the spec says | manifest.rs `the_core_field_registry_is_the_table_in_the_spec` (parses the spec table; fails when one group is changed) | b073b49 |
| r11-EB-1 | already-fixed | re-checked, tests pass | data.rs, manifest.rs (existing) | af |
| r11-ED-10 | already-fixed | re-checked; the "user pin is phase 4" wording in `docs/hardening/ext-data.md` corrected to phase 5 | metadata.rs (existing) | this branch |
| r11-ED-11 | already-fixed | re-checked (housekeeping at start and daily, tests pass) | metadata.rs, data.rs (existing) | af |
| r11-ED-12 | already-fixed | re-checked, media unit tests pass | media.rs (existing) | af |
| r11-ED-2 | already-fixed | re-checked | metadata.rs, data.rs (existing) | af |
| r11-ED-3 | already-fixed | re-checked | metadata.rs (existing) | af |
| r11-ED-4 | already-fixed | re-checked | metadata.rs (existing) | af |
| r11-ED-5 | already-fixed | re-checked | metadata.rs, data.rs (existing) | af |
| r11-ED-6 | already-fixed | re-checked: `Lutris, live` is what the hub shows and what e2e expects; the round 1 record line that said "Lutris" only is corrected | metadata.rs, e2e extensions.sh (existing) | this branch |
| r11-ED-7 | already-fixed | re-checked | metadata.rs (existing) | af |
| r11-ED-8 | already-fixed | re-checked | data.rs (existing) | af |
| r11-ED-9 | already-fixed | re-checked | metadata.rs (existing) | af |
| r5-EP-1 | already-fixed | re-checked | broker.rs, metadata.rs (existing) | af |
| r5-EP-13 | already-fixed | same as r11-ED-10 (doc wording corrected) | metadata.rs (existing) | this branch |
| r5-ES-7 | fixed | a network extension of kind metadata, library or achievements gets the Medium line "Receives the names and ids of the games it is asked about, and can send them to <hosts>"; protocol 8.1 says the GameRef is not narrowed to `[metadata] match` | manifest.rs `a_network_extension_that_reads_game_data_says_it_gets_names_and_ids` | 9457f70 |
| r5-ES-8 | already-fixed | wide entries, IP hosts and the public-only resolver are in place and tested; "any socket of its own" is the r24 sandbox work (ext-run area). The private ranges were widened by r2a-xd1-10 | broker.rs, manifest.rs (existing) | af |
| P1-UNRESOLVED-ext-data / X-SECRETS-ui-wait-remove | already-fixed | `Pending::ExtRemove` runs `host.remove` through `ext_work` (a worker), so the keyring delete never blocks the UI thread; the Remove dialog text now says what is deleted | none new (the call site is `hub_ext.rs` `ext_work`; a slow-keyring UI test needs the hub harness, not added) | this branch |
| P1-UNRESOLVED-ext-data / lco-ext-data-flake | already-fixed | the test now waits on a 5 s condition and no longer on `!is_running`; `cargo test -p lco-ext` passed in every run of this round (see notes) | data.rs (existing) | af |
| r2a-xd1-5 | fixed | a background thread retries the keyring load (1, 3, 10, 30, 60 s, then it stops); `get` and `delete` ask again (at most every 2 s) and `delete` with no reachable keyring is `Unavailable`. (fix round 2) the retry thread ends after its last pause (no idle wake-up on a machine with no keyring); a bus call of `get`/`delete` now runs on a thread of its own and the caller waits at most 2.5 s (it ran on the caller's thread, up to 10 s); `SecretStore::reconnect` (forced, ignores the 2 s pause) is used by removal. Not done: refreshing the key names when the settings page opens (the names only change through this app) | secret_service.rs tests `a_keyring_that_starts_late_is_found_without_a_save_and_delete_reaches_it`, `a_get_asks_again_and_a_delete_without_a_keyring_is_an_error`, `the_background_retries_end_after_the_last_pause` (fails with the old loop), `a_caller_never_runs_the_bus_call_on_its_own_thread` | a1c3066, this round |
| r2a-xd1-6 | fixed | `forget_secrets` deletes the keys of an id in both stores (file and keyring); `remove` calls it. (fix round 2, NEW-remove-wipes-bundled-keys) `remove` deletes only the namespace of the origin that goes (`id`, `id@user` or `id@dev`) when a shipped copy of the id is left; with nothing left it clears all three. (r2a-xd1-5-remove) when the keyring is not reached (asked once more through `reconnect`) and the extension has a secret setting, a Toast warning says keys may be left in the keyring | install.rs `removing_an_extension_forgets_keys_in_both_stores_and_its_media_references`, `removing_a_folder_that_shadows_a_shipped_id_keeps_the_shipped_keys` (fails when every namespace is deleted); secret_service.rs `removing_an_extension_says_so_when_the_keyring_could_not_be_reached` (no toast without a secret setting; fails when the warning is removed), `removing_an_extension_finds_a_keyring_that_started_after_the_app` (fails without `reconnect`) | 9caac1d, this round |
| r2a-xd1-7 | fixed | `prune_media` reads the rows in one short hold, then lists the folder once with no lock, and deletes in batches of 200 statements; eviction does file work outside the lock; `find_file` tries the known names first; `saved_media` touches all hashes in one hold. (fix round 2) the rows are read first, so a file stored during the prune (file, then row) is never seen as a row without a file | metadata.rs `pruning_thousands_of_media_files_never_makes_a_cache_read_wait` (6,000 files: worst read wait over 3 s with the old locking, under 300 ms now); media.rs `a_file_stored_while_a_prune_runs_keeps_its_row` (hook between the two steps; fails with the old order) | f9cdf25, this round |
| r2a-xd2-1 | duplicate (of r2a-xd1-7) | same change | same test | f9cdf25 |
| r2a-xd2-3 | fixed | a failure with no saved row leaves a short "error" row held off for 30 s to 5 min; a stale row whose source answers "not found" notes the try; both use the same retry hold as before | metadata.rs `a_failure_with_no_saved_value_is_not_asked_again_on_every_look`, `a_stale_value_whose_source_now_says_not_found_is_not_asked_on_every_look`; data.rs `not_found_is_cached_but_errors_are_not` (expectation changed on purpose: an error is now held off, a setting change clears it) | bb4daac |
| r2a-mrg-1 | fixed | `identity::park_moving` parks every moving identity of the whole plan first; `store_library` uses it, stops writing a failed plan (records are then saved without keys) and returns the error; `apply_ops` doc corrected. Fingerprints are `id` today, so only rows saved under another fingerprint scheme can swap; the host test builds such rows | lco-state identity.rs `a_swapped_pair_can_be_written_one_operation_at_a_time_after_parking`; data.rs `a_library_that_could_not_be_saved_is_an_error_not_a_good_scan`, `identities_that_swap_across_chunks_are_written_with_the_whole_plan_parked` (swap with 700 records between; fails when the `park_moving` call is removed) | bb3d99a, this round |
| r11-EB-6 | already-fixed | re-checked | metadata.rs, broker.rs (existing) | af |
| r11-SS-5 | already-fixed | re-checked (chunked store test passes) | data.rs (existing) | af |
| r11-SS-6 | already-fixed | re-checked | data.rs (existing) | af |
| r17-XS-1 | already-fixed | re-checked; the hash now also covers actions and sandbox state (r2a-xd1-14, r24-SB-2) | manifest.rs, install.rs (existing) | af |
| r17-XS-2 | already-fixed | re-checked | manifest.rs (existing) | af |
| r24-BC-11 | fixed | `ExtHost::consent_prompt` builds the screen with the hash of what it shows and remembers it; `grant_consent` (and `grant_consent_shown(id, hash)`) refuse when the manifest or a file changed since. The hub's consent dialog and `lco-ext enable` use `consent_prompt`. (fix round 2, NEW-shown-consent-stale) `consent_cancelled(id)` forgets the hash; the hub calls it on Cancel and `remove` calls it. A rescan does not clear it on purpose: a change after the screen must still be refused | install.rs `a_folder_changed_after_the_consent_screen_was_shown_is_not_granted`, `a_consent_screen_that_was_cancelled_does_not_judge_a_later_grant` (fails when the entry stays) | 9457f70, this round |
| r4-SD-10 | already-fixed | re-checked | manifest.rs (existing) | af |
| r4-SD-9 | already-fixed | re-checked | manifest.rs (existing) | af |
| r5-EP-14 | already-fixed | re-checked | data.rs (existing) | af |
| r5-ES-10 | already-fixed | re-checked | media.rs (existing) | af |
| r5-ES-2 | already-fixed | re-checked | install.rs (existing) | af |
| r24-BC-10 | fixed | `forget_host_data` leaves the library rows when another discovered extension without errors owns the `source_id` | install.rs `removing_the_loser_of_a_source_id_clash_keeps_the_owners_library_rows` | 9caac1d |
| r4-SD-6 | fixed | everything was in place; the stale "30 days" in the `cache.rs` header is corrected | none (comment) | this branch |
| r5-EP-17 | fixed | `achievements()` replaces a game's summary only when the source is the same or ranks higher in `source_order`; else keeps it and logs. Doc line in protocol.md and reference.md | data.rs `a_second_achievements_extension_does_not_overwrite_the_first_ones_summary` | ea0aa93 |
| r11-ED-13 | already-fixed | re-checked | metadata.rs, data.rs (existing) | af |
| r11-EH-17 | already-fixed | re-checked | metadata.rs (existing) | af |
| r24-BC-7 | already-fixed | re-checked | manifest.rs (existing) | af |
| r5-EP-18 | already-fixed | re-checked | manifest.rs (existing) | af |
| r2a-xd1-3 | fixed | (fix round 2) the hash no longer skips `.git`, `.hg`, `.svn`, `.jj`: python can import from them. Only `__pycache__` folders and the top-level `.git/index` and `.git/index.lock` (what `git status` rewrites) are left out. A data or log file an unsandboxed extension writes into its own folder still counts as a change; `.pyc` outside `__pycache__` counts. Known gap: code in `__pycache__` is not covered (it is only written without the sandbox) | manifest.rs `git_index_is_not_a_change_but_other_files_in_version_control_folders_are` (a changed `.git/payload.py`, new files in `.hg`, `.svn`, `.jj`, a nested `.git/index`; fails when `.git` is skipped as a folder) | this round |
| r2a-xd1-9 | fixed | the cache key includes a hash of a non-empty body (an empty body keeps the old key); a saved body over the caller's `max_bytes` is a miss, also for stale-if-error | broker.rs `a_cached_get_depends_on_its_body_and_respects_max_bytes` | 5012453 |
| r2a-xd1-10 | fixed | `is_private_addr` unwraps NAT64 and 6to4 and IPv4-compatible addresses and blocks 198.18/15, 192.0.0/24, documentation ranges, 240/4, local-use NAT64, Teredo, 2001:db8::/32, 100::/64; `check_url` allows ports 443 and 8443 only (the manifest has no port field, so no "unless the manifest names it") | broker.rs `nat64_6to4_and_reserved_ranges_are_private_and_odd_ports_are_refused` | 5012453 |
| r2a-xd1-11 | fixed | one process-wide lock around the read-modify-write of `FileSecrets`, a unique temp name per call | data.rs `two_threads_saving_keys_to_the_private_file_lose_none` (two threads, 200 saves) | a1c3066 |
| r2a-xd1-14 | fixed | `manifest_hash` covers the action table (id, `open_url`, `command`, `rpc`, `long_running`) | manifest.rs `consent_covers_the_action_table_and_the_sandbox_state` | 9457f70 |
| r2a-xd2-2 | fixed | `SourceError::Cancelled` is handled first: no note, no hold; once the cancel flag is set (or a source says cancelled) no further source is called, saved values still show | metadata.rs `a_cancelled_lookup_is_not_a_failure_and_stops_asking_other_sources`, `the_cancel_flag_is_checked_between_sources` (fails without the flag check at the top of the loop) | bb4daac, this round |
| r2a-xd2-4 | fixed | `dir_size` returns a `DirSize` (bytes, why partial, stopped): an unreadable subfolder is skipped and the text says "at least N (reason)"; hard links count once; a scan stopped by the entry cap or 5 s gives "at least" with a 6 hour ttl instead of an uncached error; an unreadable top folder says so. Decision: symbolic links are not followed and not flagged, like `du` (documented in reference.md). (fix round 2) `DiskSizeSource::fetch_limited` takes the entry cap | metadata.rs `disk_size_skips_what_it_cannot_read_counts_links_once_and_says_when_it_is_a_lower_bound`; `a_stopped_disk_scan_is_kept_for_six_hours` (a stopped scan is not asked again after 2 h, is after 6 h; fails without the ttl) | f7899f0, this round |
| r2a-xd2-5 | fixed | `unauthorized` keeps the saved answer, shown stale, status `needs_setup` with the hint | metadata.rs `an_unauthorized_answer_keeps_the_saved_value_and_asks_for_setup` | bb4daac |
| r2a-xd2-6 | fixed | `text`, `secondary` at most 200 characters without control characters, `icon` a short plain name, `url` at most 2000; blank list items removed and an all-blank list is empty; media refs keep only the keys of protocol 8.3 | metadata.rs `field_text_icon_and_blank_list_items_are_bounded`; `media_entries_keep_only_the_keys_of_the_protocol` (fails when the key whitelist is off) | f7899f0, this round |
| r2a-xd2-8 | fixed | after a media store the total cap is applied too (`prune_media_keeping`, never the file just stored); `store_library` and `library_refresh` return the error instead of `Ok`; the missing marks are one statement (`library_records_scan_done`) | media.rs `the_total_media_cap_holds_right_after_a_fetch` (and `the_total_media_cap_is_applied_by_housekeeping` now stores behind the host's back); data.rs `a_library_that_could_not_be_saved_is_an_error_not_a_good_scan`, `library_refresh_returns_the_error_of_a_failed_save` (fails when library_refresh drops the error) | bb3d99a, this round |
| r2a-xd2-9 | fixed | each media store writes a temp file of its own name; a failed rename with the target present counts as stored | media.rs `many_threads_storing_the_same_bytes_all_succeed` | f9cdf25 |
| r2a-mrg-4 | fixed | `forget_extension` also deletes the media references and the origin row | install.rs `removing_an_extension_forgets_keys_in_both_stores_and_its_media_references` | 9caac1d |

Fix round 2 (this round, items from the verifiers)

* NEW-doc-dup-line: the doubled line in the `manifest_hash` doc comment is deleted (consent.rs).
* NEW-prune-media-race is the same finding as r2a-xd1-7-race: one fix, rows first (see r2a-xd1-7).
* `.git/index` rewrites (git status) do not withdraw consent; every other file in `.git`, `.hg`, `.svn`, `.jj` does.
* Removing a user or dev folder that shadows a shipped extension deletes only that origin's keys.

## Notes

Decisions and defaults

* Consent value `v3:<manifest>:<content>:<b|p>`. Every user extension asks once more after this change
  (the `v2` value has no sandbox state). Hash limits 20,000 files and 512 MiB.
* A user folder that takes over a shipped id, or the other way round, wipes the old id's host data
  (kv, queued events, settings, data folder, library rows, consent and the enabled flag). When the user
  removes the shadow, the shipped extension comes back without its old settings and enabled flag.
* Failures with no saved value are held off 30 s to 5 min (the source's `negative_ttl_s`, clamped).
* Ports: 443 and 8443 only for `host.http`.
* Core field registry follows the spec table; kinds changed for `developer`, `publisher` (text, were
  list), `maturity_rating` (rating, was chip). Group names `play`, `compat` are gone. Merge note: the docs area then moved the spec table to chip, list and list for these three (r19-SR-7: a maturity rating is a short label, a game can have several developers), so the registry has those kinds again (the integrator's change, with reference.md).
* Touched other areas: `crates/lco-state` (`identity::park_moving`, `library_records_scan_done` as one
  statement), `crates/lco-ui/src/hub_ext.rs` (the consent dialog calls `consent_prompt`; Remove dialog
  text), `crates/lco-ext/src/bin/lco-ext.rs` (`consent_prompt`).
* `.worktrees/h4-ext-data` tests that changed on purpose: `data.rs` `not_found_is_cached_but_errors_are_not`
  (an error is held off), `media.rs` `the_total_media_cap_is_applied_by_housekeeping` (stores behind the
  host's back, because the cap now holds right after a fetch), the existing consent tests (new signatures).

Live checks for docs/final-round.md

* Real keyring: start the app before the wallet is unlocked or running (login race), then open an
  extension page with a saved key: it should find the key without retyping; remove an extension that
  has a key and check the item is gone in the wallet (KWallet manager).
* Switch "Store keys in a private file" on, save a key, switch it off, remove and reinstall the same id:
  no key.
* Open the consent dialog of a user extension, change a file of it in the folder, press Allow: the dialog
  refuses with "changed after the consent screen was shown".
* Install a user extension with a 70 MiB data file and check that Allow and the next start take a
  second or two and not longer.
