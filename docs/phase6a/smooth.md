> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Phase 6a, after the install: Slint's interpreter with a patch

Branch `phase6a-smooth`, cut from b00d07d (phase 6a, what is installed), 30 November 2026, label smooth-app. One thing
changes for the console: `slint-interpreter` 1.19.0 is built from `vendor/slint/slint-interpreter` with the patch beside it.
No theme, no other code and no other crate changes. What the patch does is in the head of
`vendor/slint/slint-interpreter.patch`, how it is kept and how it is taken out in [vendor/README.md](../../vendor/README.md).

The patch was made by the phase lead with a profiler (30 November): most of the main thread's work in a frame was the
interpreter copying the theme's code before it ran it. It is the same file that phase nxe1 takes over for the NXE theme;
here are the interpreter's hunks only. The renderer's hunks of that phase are not in this branch: they save nothing on the
console's looks (whole run of the default look: 57.9 G instructions before, 36.5 G with the interpreter's patch, 36.9 G with
both).

## What changes in the repository

| File | Why |
|---|---|
| `vendor/slint/slint-interpreter/` | the crate as it is built: 26 files, the release without `tests`, `benches` and cargo's own files, with the patch; its licence folder `LICENSES/` |
| `vendor/slint/slint-interpreter.patch`, `.sha256` | the whole difference to the release (10 files, +399 -140 lines) with a head that says what and why; the SHA-256 sums of the release |
| `vendor/README.md`, `vendor/rustfmt.toml` | what, why, licence, how to take a new release, how to take the patch out; no tool formats the folder |
| `scripts/vendor-slint.sh` | `take` (unpack a release from cargo's cache and patch it), `diff` (write the patch again), `check` (offline). Phase nxe1's script, for one crate |
| `Cargo.toml` | `[patch.crates-io]` with one line, `exclude = ["vendor"]` |
| `Cargo.lock` | the interpreter's `source` and `checksum` lines are gone, nothing else |
| `crates/lco-themes/tests/smooth.rs` | 21 tests (below) |
| `docs/third-party.md`, `docs/third-party-crates.md`, `README.md`, `scripts/third-party-crates.py`, `scripts/check-docs.py`, `scripts/test-check-docs.py` | the licence notes; the list of crates knows crates that are built from `vendor/` (phase nxe1's change of the scripts, as it is there) |

## The tests

All in `crates/lco-themes/tests/smooth.rs`, in `make check`. A counting allocator (the test program's own) measures what a
piece of work asks for, so the tests that nothing is copied do not depend on the machine or its load.

| Test | What it looks at | With the release |
|---|---|---|
| `smooth_vendor_is_patch_of_release` | the folder with the patch taken out is the release, file by file (SHA-256) | fails |
| `smooth_vendor_is_what_is_built` | the build takes the crate from here | fails |
| `smooth_vendor_script` | `scripts/vendor-slint.sh` on a small made-up release | fails |
| `smooth_a_call_does_not_copy_the_function` | bytes of a call, short and long body | fails: 5,416 and 224,104 bytes, with the patch 464 and 464 |
| `smooth_instances_share_the_code` | bytes of one more instance and of its code's run, short and long code in 14 places | fails: up to 108 KB more for long code when it is made, 163 KB in an animation's run; with the patch the same for both |
| `smooth_a_struct_is_not_copied_to_be_read` | a struct of 2 and of 200 fields, read and as a default | fails: 81,188 bytes for a read of the large one, with the patch 480 for both |
| `smooth_positions_and_item_properties_are_read_in_place` | a pointer move over 1 and over 101 items | fails: 7,360 and 382,560 bytes, with the patch 128 and 128 |
| `smooth_instances_share_the_tables_of_their_tree` | bytes of each item of one more row | fails: 12,646, with the patch 557 |
| `smooth_code_runs_again_while_it_runs` | functions through several instances and back | passes |
| `smooth_handlers_are_replaced_while_code_runs` | Rust sets callbacks while code runs, change handlers start each other | passes |
| `smooth_an_item_goes_away_while_its_code_runs` | a row, a condition and a popup go away in their own click | passes |
| `smooth_a_struct_belongs_to_who_writes_to_it` | writing to a field changes one value only (properties, variables, arguments, rows, Rust), missing fields get their defaults | passes |
| `smooth_the_default_of_a_struct_is_nobodys` | defaults with lists: two instances, two types | passes |
| `smooth_two_compilations_do_not_meet` | two themes with the same names in one process, one of them dropped | passes |
| `smooth_every_place_runs_its_own_code` | bindings, change handlers, timers, conditions, models, states, transitions and animations, each with a value of its own | passes |
| `smooth_arguments_have_their_types` | a list as an argument, read past its end, in every kind of function and callback | passes |
| `smooth_numbers_are_computed_as_before` | every operator with odd numbers (NaN, -0, infinities, mixed types) | passes |
| `smooth_local_variables_are_those_of_their_block` | shadowed names, loops over blocks, returns | passes |
| `smooth_the_order_is_the_same` | the order of init code, handlers and bindings | passes |
| `smooth_reloads_do_not_pile_up` | 80 reloads of a theme in one process: the memory in use | passes |
| `smooth_threads_give_their_memory_back` | 60 threads that each make a theme: the memory in use | passes |

Each test fails when the code it is for is broken: the program `mutate.py` (in the sandbox folder) broke the vendored crate
in 51 places, one at a time (the patch taken back part by part, wrong indices, wrong types, shared structs that are written
to, tables of another item): 50 are caught. The one that is not copies the interval of a timer before it runs, and that is
always a reference to a property (the compiler makes it so), so nothing of any size is copied.

## Numbers

Method: run A of the frame bench (`tests/bench/frame-bench.sh`: release build with `e2e`, hidden, 2560x1440 at 60 Hz, 5009
games with covers). Other agents built on the machine all the time, so CPU times are noisy; the number of instructions the
main thread runs in user space is not (`prof-run.sh WHO THEME count` in the sandbox: `perf_event_open` for the main thread,
per segment of run A). Before = b00d07d, after = b00d07d with the patch.

**The lead's numbers** (30 November, 09:12; a base and a Silver Blades run each, main thread, instructions per frame):

| Look | Case | Before | After | Less |
|---|---|---|---|---|
| base | Library at rest | 39.4 M | 20.6 M | 48 % |
| base | focus moves | 43.1 M | 26.1 M | 39 % |
| base | scroll | 62.8 M | 35.1 M | 44 % |
| base | tab switch | 60.9 M | 36.0 M | 41 % |
| base | the whole run | 58.4 G | 36.1 G | 38 % |
| silver-blades | Library at rest | 28.9 M | 15.0 M | 48 % |
| silver-blades | focus moves | 28.9 M | 16.4 M | 43 % |
| silver-blades | scroll | 39.9 M | 22.5 M | 43 % |
| silver-blades | tab switch | 54.5 M | 38.4 M | 30 % |
| silver-blades | the whole run | 42.5 G | 27.8 G | 35 % |

His frame bench runs (means, CPU ms per frame, all threads; base three runs each, Silver Blades two): base Home 1.14, now
1.00; Library at rest 2.99, now 2.46; focus moves 4.64, now 3.85; scroll 6.34, now 5.53; tab switch 8.22, now 7.61; memory
settled 507 MB, now 495; with the Library 573, now 541; after the full scroll 622, now 596. Silver Blades: Library at rest
2.10, now 1.50; focus moves 3.30, now 2.50; scroll 5.27, now 3.49; tab switch 7.24, now 5.04.

## Defaults chosen

- **SM-1** The patch is not offered to Slint. Nobody does that without the user's word (Q-98).
- **SM-2** The interpreter only: the renderer's hunks stay with phase nxe1.
- **SM-3** The complete source of the crate is in the repository and not a git dependency, so a build needs no network and
  the source of what is installed lies beside it.
- **SM-4** The crate's own tests and benches are not in `vendor/` (they are not built here).
- **SM-5** The scripts and the third-party pages are phase nxe1's, for one crate. Who merges the two branches takes nxe1's
  and adds the interpreter as its fourth crate.

## After the review (30 November 2026, branch nxe-merge)

Three reviewers compared the patch with the release; their findings are in the patch as corrections: the order in which a
position's four numbers are evaluated, values that are never equal to themselves, the end of a thread, memory that a thread or
a dropped compilation kept, blocks with many local variables, the feature ffi. The interpreter's patch and file list are part
of `vendor/slint.patch` and `vendor/slint.sha256` since then (the files `vendor/slint/slint-interpreter.*` named above are
gone), and the two tests of them are those of `nxe1_vendor.rs`. The console was built and looked at with the corrections; the
reviewers' large comparisons were run with the corrections of the interpreter (all but the local variables' map), not again
with this build.
