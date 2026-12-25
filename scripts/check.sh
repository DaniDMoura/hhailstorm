#!/usr/bin/env bash
set -euo pipefail

if grep -rn --exclude-dir=ui "iced_test" crates/hhailstorm/tests/; then
    echo "error: add iced_test::Simulator suites as submodules under crates/hhailstorm/tests/ui/" >&2
    exit 1
fi

cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
ICED_BACKEND=tiny-skia ICED_TEST_BACKEND=tiny-skia cargo test --workspace

if cargo deny --version >/dev/null 2>&1; then
    advisory_db="${CARGO_HOME:-$HOME/.cargo}/advisory-dbs"
    if [ -w "$advisory_db" ]; then
        cargo deny check licenses advisories
    else
        cargo deny --offline check licenses
        echo "note: advisory DB path not writable ($advisory_db); skipped online advisories check (enforced in CI)"
    fi
else
    echo "note: cargo-deny not installed locally (enforced in CI)"
fi
