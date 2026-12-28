# lutris-console: developer entry points. Everything nice'd; nothing touches the real desktop.
CARGO ?= nice -n 15 cargo
JOBS  ?= 8
FIXTURE_DIR ?= target/fixture
SHOT ?= target/hidden/home.png
CLEAN_ENV = env -u WAYLAND_DISPLAY -u DISPLAY -u PULSE_SERVER -u PIPEWIRE_REMOTE -u DBUS_SESSION_BUS_ADDRESS
# 2026-12-19: the old Hub host, its `--script` / `--fake` / `--bench` / `--snapshot` / `--theme-dev` / `--safe-mode`
# flags, the cargo feature `e2e` of lco-ui and the end-to-end / golden / bench scripts that drove them are gone. What is
# left: the unit and integration tests (`make check`), the NXE picture net (`make golden-nxe`), the NXE baseline
# (`make nxe-baseline`), the installer test, the hidden-run harness (tests/bench/run-hidden.sh) and the focus client.

.PHONY: golden-nxe nxe-baseline lint helper-test audit-assets check fmt clippy test build release fixture run-hidden clean-fixture nested-activate input-idle install-test check-docs run-hidden-test

# run-hidden.sh --clean-exit fails a run whose command did not exit with 0 (hidden, about 15 s)
run-hidden-test:
	tests/bench/isolate-guard-test.sh
	tests/bench/clean-exit-test.sh

# the documents say what the code does (links, config keys, stale claims, ledger and fate rows)
check-docs:
	python3 scripts/check-docs.py

# the sandbox tests must run here: a missing bwrap fails them (LCO_REQUIRE_SANDBOX=0 to allow)
check:
	python3 scripts/check-docs.py
	python3 scripts/test-check-docs.py
	python3 -I scripts/check-secrets.py --self-test
	python3 -I scripts/check-secrets.py
	python3 scripts/test-compare.py
	python3 -I scripts/test-audit-assets.py
	python3 scripts/test-gen-theme-api-doc.py
	python3 scripts/gen-theme-api-doc.py --check
	python3 -I scripts/third-party-crates.py --check
	python3 -I scripts/third-party-licences.py --check
	cargo fmt --check
	$(CARGO) clippy -j $(JOBS) --all-targets -- -D warnings
	LCO_REQUIRE_SANDBOX=$(or $(LCO_REQUIRE_SANDBOX),1) $(CARGO) test -j $(JOBS)

# the source lints (tests/lint): each script on its own, the first failure stops
LINT_SCRIPTS = $(sort $(wildcard tests/lint/*.sh))
lint:
	@for s in $(LINT_SCRIPTS); do echo "=== lint: $$s"; bash $$s || exit 1; done; echo "LINT PASS"

# the helper's unittest suite on a fresh synthetic fixture (--yml-shapes) inside isolate.sh
HELPER_FIXTURE_DIR ?= target/fixture-helper
helper-test:
	FIXTURE_DIR=$(HELPER_FIXTURE_DIR) tests/helper-test.sh

# window activation strategies against a nested KWin (KwinScript, WindowsRunner, Chain); the test client is built from tests/e2e/focus-client
nested-activate:
	crates/lco-desktop/tests/nested_activate.sh

# the SDL reader idles quietly and stops at once (hidden, no input devices)
input-idle:
	tests/input-idle.sh

# installer test against a fake home, with the release binary built first
install-test: release
	tests/install-test.sh

build:
	$(CARGO) build -j $(JOBS)

release:
	$(CARGO) build -j $(JOBS) --release

# synthetic Lutris world (fake games 900001+) in $(FIXTURE_DIR); LCO_LUTRIS_DATA_DIR=$(FIXTURE_DIR)/data/lutris
fixture:
	rm -rf $(FIXTURE_DIR)
	$(CLEAN_ENV) python3 tests/fixture/build_fixture.py $(abspath $(FIXTURE_DIR))

# run the app in a nested KWin against the fixture and save a screenshot to $(SHOT)
run-hidden: build fixture
	mkdir -p $(dir $(SHOT))
	$(CLEAN_ENV) tests/bench/run-hidden.sh --out $(abspath $(SHOT)) --fixture $(abspath $(FIXTURE_DIR)) \
	  --env LCO_LUTRIS_DATA_DIR=$(abspath $(FIXTURE_DIR))/data/lutris \
	  -- $(abspath target/debug/lutris-console) --windowed

# the NXE picture net (tests/nxe-net/README.md): a fixed walk through the NXE console, pictures against
# tests/nxe-net/golden. Uses the release build in target/bench (cargo build --release --target-dir target/bench
# -p lco-ui -p lco-themes --bins). `make golden-nxe ARGS="--update --twice"` rewrites the goldens.
golden-nxe:
	tests/nxe-net/run.sh $(ARGS)

# the NXE console's RAM and frame time against a saved baseline (tests/bench/nxe-baseline.sh; about 32 min at the
# default 5 runs and 1 warm-up per build; exit 1 over a limit, 5 inconclusive)
# `make nxe-baseline BASE=tests/bench/baselines/nxe-<name>.txt ARGS="--bin path/to/lutris-console"`
nxe-baseline:
	@test -n "$(BASE)" || { echo 'make nxe-baseline: give BASE=tests/bench/baselines/nxe-<name>.txt'; exit 2; }
	tests/bench/nxe-baseline.sh check $(BASE) $(ARGS)

# licence and trade-dress audit of the shipped themes (spec phase 3, 9.5)
audit-assets:
	python3 -I scripts/audit-assets.py
