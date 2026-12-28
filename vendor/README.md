# vendor: crates that are built from here

Cargo takes these crates from this folder and not from crates.io: by the `[patch.crates-io]` lines and the `path` lines
of the workspace's `Cargo.toml`. The folder is no part of the workspace (`exclude = ["vendor"]`): `cargo test`, clippy and
`cargo fmt` of the project leave it alone, and no build needs the network for it.

| Folder | Crate | Version | Licence | Here because | Changed |
|---|---|---|---|---|---|
| `slint/i-slint-core` | Slint's runtime | 1.19.0 | GPL-3.0-only | the project changes it | `slint.patch` |
| `slint/i-slint-compiler` | Slint's compiler | 1.19.0 | GPL-3.0-only | the project changes it | `slint.patch` |
| `slint/i-slint-renderer-skia` | Slint's renderer with Skia | 1.19.0 | GPL-3.0-only | the project changes it | `slint.patch` |
| `slint/slint-interpreter` | Slint's interpreter: it runs the themes' `.slint` files | 1.19.0 | GPL-3.0-only | the project changes it | `slint.patch` |
| `gltf` | reads glTF files (the avatars) | 1.4.1 | MIT OR Apache-2.0 | it was not in the lock file | only `Cargo.toml` |
| `gltf-json`, `gltf-derive` | parts of gltf | 1.4.1 | MIT OR Apache-2.0 | the same | no |
| `glam` | vectors, matrices, quaternions | 0.34.3 | MIT OR Apache-2.0 | the same | only `Cargo.toml` |
| `byteorder` | gltf needs it | 1.5.0 | Unlicense OR MIT | the same | only `Cargo.toml` |
| `inflections` | gltf-derive needs it | 1.1.1 | MIT | the same | no |

Every folder has the licence files its release came with (Slint: `LICENSES/`). What the project owes their authors is in
[docs/third-party.md](../docs/third-party.md); the list that is compared with `Cargo.lock` is in
[docs/third-party-crates.md](../docs/third-party-crates.md).

## Slint

`slint/` is what crates.io has as i-slint-core, i-slint-compiler, i-slint-renderer-skia and slint-interpreter 1.19.0,
without `tests`, `benches`, `Cargo.lock`, `Cargo.toml.orig` and `.cargo_vcs_info.json`, and with one patch on top,
`slint.patch`. The head of the patch says what it changes: nine properties for perspective, masks and reflections, a clock
with fractions of a millisecond, an interpreter that reads a theme's code in place, keeps none of the compiler's trees
([docs/phase6a/smooth.md](../docs/phase6a/smooth.md)) and lets the last build's trees go piece by piece, and a renderer that keeps what it would make again and gives back the video memory nothing holds while a game has the screen. `slint.sha256` names the released `.crate` files (with the checksums of crates.io) and the SHA-256 sum of
every released file. Slint comes under three licences; the project uses it under the GPL-3.0-only, the patch is
GPL-3.0-only as well (docs/third-party.md). The two `MadeWithSlint-logo-*.svg` (CC-BY-ND-4.0) must never be changed.

Tests, all in `crates/lco-themes/tests/nxe1_vendor.rs`:

| Test | Red when |
|---|---|
| `vendor_is_patch_of_release` | a file of `slint/`, with the patch taken out again, is not the released one, is missing or is new |
| `vendor_patch_draws_card` | a card that is turned, masked and mirrored is not where the geometry puts it, or a click on it arrives elsewhere |
| `vendor_clock_has_fractions` | `animation-tick()` or `animate` goes by whole milliseconds on the real clock |
| `vendor_clock_whole_steps_as_before` | a clock that is stepped in whole milliseconds moves things otherwise than the released Slint does |
| `smooth_*` (`smooth.rs` beside it) | the interpreter does what it was patched not to do, or a theme sees something else than with the released one |
| `vendor_slint_script` | `scripts/vendor-slint.sh` does not take, check or write the patch of a small made-up release |

**Change something by hand.** Edit the file in `slint/`, then `scripts/vendor-slint.sh diff` (writes `slint.patch` again;
say in its head what is new, and when) and `scripts/vendor-slint.sh check`. A new file or a removed one is not planned for.

**Take a new release of Slint** (say 1.20.0):

1. In `Cargo.toml` write the new version at `slint`, `slint-interpreter`, `slint-build`, `i-slint-backend-testing` and
   `i-slint-renderer-skia`, and take the four lines of Slint out of `[patch.crates-io]` for the moment. `cargo fetch`
   brings the released crates into cargo's cache (a download). Put the four lines back.
2. Delete `vendor/slint` (git has it), then `scripts/vendor-slint.sh take 1.20.0`: it unpacks the four crates, writes
   `slint.sha256` again and puts the patch on.
3. If the patch does not fit, the script says so and leaves the rejected hunks as `.rej` files beside the files they belong
   to: put each in by hand, delete the `.rej` files. Look at the release notes for what Slint has by itself now: a property
   of the patch that Slint gained under another name goes out of the patch, and the themes move to Slint's name.
4. `scripts/vendor-slint.sh diff`, `scripts/vendor-slint.sh check`.
5. A build brings `Cargo.lock` up to date; then `scripts/third-party-crates.py`, and the versions in this page and in
   docs/third-party.md.
6. `make check`, then look at what is drawn: `make golden`, `make golden-api`, `make golden-real`, and the frame bench
   (`tests/bench/frame-bench.sh`) before and after. With no theme using the nine properties a build with the patch must
   draw the same bytes as one without it (how that was measured: docs/phasenxe1/contract-vendor.md).

**Give the patch up.** Take the four lines out of `[patch.crates-io]`: Slint comes from crates.io again, and every theme
that uses one of the nine properties no longer compiles.

## The figure crates

What the avatars (`lco-avatar`, phase nxe1) need and the lock file did not have. They were taken from shallow clones of
their public repositories, since no downloads were made for them: `src/`, the licence files and `Cargo.toml`, nothing else
(the sample files of glTF have licences of their own). `src/` and the licences are byte for byte those of the clone. From
the `Cargo.toml` of gltf, glam and byteorder the parts for the crate's own tests, benches and examples are taken out; the
`path` line of gltf points at the folder beside it, and gltf's code without a user is no warning (`dead_code`).
`figure-crates.sha256` names the repositories and commits and has the sum of every file.

gltf, gltf-json and gltf-derive are the repository's state of 11 May 2026, which calls itself 1.4.1 as the release of 2024
does and is newer than that.

`vendor_figure_crates_sums` (the same test file) is red when a byte or a licence file is not as listed;
`vendor_figure_crates_read_a_glb` builds them and reads a small figure file; `vendor_figure_script` runs the script on
made-up clones. By hand: `scripts/vendor-figure.py --check`.

**Take a new version:** a shallow clone of the repository, its commit and version into the table of
`scripts/vendor-figure.py`, then `scripts/vendor-figure.py <folder of the clones>`. Look at what changed (`git diff vendor/`),
at the licences first; a build brings `Cargo.lock` up to date; `scripts/third-party-crates.py`; this page; `make check`.

## Do not

* `cargo fmt --all`, or any other tool that rewrites files, over this folder (`rustfmt.toml` here stops rustfmt).
* Put a crate here that could come from crates.io unchanged: a change of the lock file is enough for that, when the user
  agrees to the download.
