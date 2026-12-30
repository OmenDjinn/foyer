# Building from source

Internally the program, its crates and its folders are named `lutris-console` / `lco-*`.

    nice -n 15 cargo build --release        # binary: target/release/lutris-console

Needs Rust 1.95 or newer, the system SDL3 library (pkg-config `sdl3`), make and a C compiler (the
allocator, jemalloc, is built from source; `--no-default-features` keeps the system's malloc instead) and network on
the first build (Skia prebuilt binaries). Dependencies are pinned exactly; `Cargo.lock` is committed.

The AppImage: [packaging/appimage/README.md](../packaging/appimage/README.md). Arch packages: [packaging/arch/README.md](../packaging/arch/README.md).

## Run

    target/release/lutris-console [--windowed] [--version] [--help]
    LCO_LUTRIS_DATA_DIR=/path/to/lutris-data target/release/lutris-console   # other Lutris data

An argument the console does not know prints the usage and exits 2 without starting anything.

## Install from a build

    scripts/install.sh [--no-build] [--binary PATH] [--dry-run]   # ~/.local/bin, desktop file and icon under ~/.local/share
    scripts/uninstall.sh [--purge [--yes] [--backups]]             # removes what install.sh installed

`install.sh` installs: `~/.local/bin/lutris-console`, `~/.local/bin/lco-theme` (the theme
checker; the app loads no theme but the shipped ones without it), the desktop file and the icon
under `~/.local/share`, the shipped themes (the theme library, Lumen and Iris) under `~/.local/share/lutris-console/shipped-themes/`,
the NXE theme under `~/.local/share/lutris-console/shipped-nxe/`, and a manifest listing what it installed with checksums. `uninstall.sh` removes exactly those
files (one that changed since is left alone and reported) and what Foyer's own updates kept (`updates/`; Foyer files that you had edited by hand stay in `updates/changed`). Your data stays: the script lists the folders (config, `state.db` with extension data and your own themes and extensions, the pga.db backups, logs, cache) and what each holds. `--purge` alone only lists what it would delete; `--purge --yes` deletes the config, data, state and cache folders but keeps `backups/` (the dated copies of Lutris's `pga.db`, which may be the only copy left); add `--backups` to delete those too. It refuses to overwrite files it did not install,
prints every path, and touches nothing else. `tests/install-test.sh` checks both scripts against a fake HOME.

## Tests

    make check              # check-docs, fmt, clippy -D warnings, unit tests (the docs ledger rule reads `docs/hardening/ledger-snapshot.json`, a copy of the reviewer ledger, which no longer changes; `LCO_LEDGER` points it at another file)
    tests/bench/nxe-mem-probe.sh LABEL BIN  # where the app's memory goes, at four moments of one hidden run
    make nested-activate    # the real window-activation strategies against a nested KWin
    make input-idle         # the pad reader idles quietly and stops at once (hidden, no devices)
    make install-test       # the install and uninstall scripts on a fake HOME, with the release binary
    crates/lco-core/tests/readback.sh  # category writes read back through Lutris's own Python API
    make fixture            # fake Lutris world in target/fixture (games 900001+)
    make run-hidden         # run the app in a nested KWin on the fixture, screenshot in target/hidden/
    tests/integration-core/run.sh   # lco-core against real Lutris (hidden)
    tests/install-test.sh   # install scripts on a fake HOME

Hidden runs never touch the real desktop; see `tests/bench/README.md` and
`tests/fixture/README.md`. The old `--script` runner and its `e2e` words were deleted 2026-12-19 with the Hub host; the NXE console is tested by the picture net (`tests/nxe-net`). Switches: `LCO_TEST_MODE=1` (test runs), `LCO_GAME_SCOPE=0` (start a game as a plain child of the console instead of in its own systemd user scope; the scope is used only when the console runs under the user's systemd manager and `systemd-run` exists), `RUST_LOG` (without it the log keeps warnings and errors of everything and the info lines of the console's own crates), `LCO_THEMES_DIR` and `LCO_EXTENSIONS_DIR` (colon lists of extra folders), `LCO_USE_SOURCE_THEMES=1` (read `themes/` of a source checkout in a release build), `LCO_BUILTIN_THEMES` (the built-in themes folder), `LCO_BUNDLED_EXTENSIONS_DIR` (the bundled extensions folder), `LCO_EXT_SANDBOX=off`, `LCO_LUTRIS_DATA_DIR`, `LCO_NESTED_ACTIVATION=1`. The memory record: while the file `~/.local/state/lutris-console/memory.log` is there, the console adds a line a minute to it about its memory and its frames (numbers only), and one each time memory is given back, moved to zram or read in again; `touch` starts the record, `rm` ends it, nothing else creates the file, and `scripts/memory-log.py` sums it up.

## Layout

    crates/          the Rust code: lco-core (Lutris access, settings), lco-ui (the program), lco-nxe (the NXE
                     look's host), lco-themes (theme engine), lco-ext (extensions), lco-setup (the wizard) and others
    nxe/             the NXE theme
    themes/          lco (the Theme API and widgets), lumen, iris and test themes (_golden-*, _test-widgets)
    extensions/      cyberpunk-mods, examples, tests
    steam-plugin/    the optional Steam add-on (Millennium)
    helper/          the Python helper that talks to Lutris
    vendor/          crates of others that are built from here (vendor/README.md)
    packaging/       AppImage, Arch packages, desktop file and icon
    scripts/         install, uninstall, release and checks
    tests/           fixtures, hidden-run harness, picture tests (nxe-net)
    docs/            privacy, removal, updates, themes, extensions, design records
    research/          test data of the shader page (the research notes are not published)
