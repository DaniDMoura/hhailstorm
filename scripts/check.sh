#!/usr/bin/env bash
set -euo pipefail

if [ "${CI:-}" != "true" ]; then
    export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"
fi

if git rev-parse --is-inside-work-tree >/dev/null 2>&1; then
    iced_test_hits="$(git grep -n "iced_test" -- crates/openhailstorm/tests/ ':!crates/openhailstorm/tests/ui/' || true)"
else
    iced_test_hits="$(grep -rn --exclude-dir=ui "iced_test" crates/openhailstorm/tests/ || true)"
fi
if [ -n "$iced_test_hits" ]; then
    echo "$iced_test_hits"
    echo "error: add iced_test::Simulator suites as submodules under crates/openhailstorm/tests/ui/" >&2
    exit 1
fi

cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings

./scripts/check-glossary.sh

bash -n \
    packaging/arch/openhailstorm/PKGBUILD \
    packaging/arch/openhailstorm/openhailstorm.install \
    packaging/arch/openhailstorm-bin/PKGBUILD \
    packaging/arch/openhailstorm-bin/openhailstorm.install

if command -v desktop-file-validate >/dev/null 2>&1; then
    out="$(desktop-file-validate packaging/linux/io.github.danidmoura.openhailstorm.desktop 2>&1)"
    if [ -n "$out" ]; then
        echo "$out" >&2
        exit 1
    fi
else
    echo "note: desktop-file-validate not installed locally (enforced in CI)"
fi

cargo test -p openhailstorm-hid --features hardware-tests --no-run

ICED_BACKEND=tiny-skia ICED_TEST_BACKEND=tiny-skia cargo test --workspace

diff -u packaging/linux/69-openhailstorm.rules <(cargo run --quiet --package openhailstorm -- --print-udev-rule)

if cargo deny --version >/dev/null 2>&1; then
    advisory_dir="${CARGO_HOME:-$HOME/.cargo}/advisory-dbs"
    if [ "${CI:-}" = "true" ] || [ -w "$advisory_dir" ] || { [ ! -e "$advisory_dir" ] && [ -w "${CARGO_HOME:-$HOME/.cargo}" ]; }; then
        cargo deny check licenses advisories bans
    else
        echo "note: $advisory_dir is read-only (sandbox); running offline license and bans check (full advisories check runs in CI)"
        cargo deny --offline check licenses bans
    fi
else
    echo "note: cargo-deny not installed locally (enforced in CI)"
fi
