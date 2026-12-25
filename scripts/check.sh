#!/usr/bin/env bash
set -euo pipefail

if grep -rn --exclude-dir=ui "iced_test" crates/hhailstorm/tests/; then
    echo "error: add iced_test::Simulator suites as submodules under crates/hhailstorm/tests/ui/" >&2
    exit 1
fi

cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings

# Mechanical glossary guardrail for unambiguous forbidden synonyms (GLOSSARY.md)
if grep -rnEi '\b(keymap|layer_?0|layer_?2|magic_fn|dirty_buffer|hardware_slot)\b' crates/; then
    echo "error: forbidden GLOSSARY.md synonym found in crates/ (use Layer, Base Layer, FN Layer, Draft, Keyboard)" >&2
    exit 1
fi

ICED_BACKEND=tiny-skia ICED_TEST_BACKEND=tiny-skia cargo test --workspace

if cargo deny --version >/dev/null 2>&1; then
    advisory_dir="${CARGO_HOME:-$HOME/.cargo}/advisory-dbs"
    if [ "${CI:-}" = "true" ] || [ -w "$advisory_dir" ] || { [ ! -e "$advisory_dir" ] && [ -w "${CARGO_HOME:-$HOME/.cargo}" ]; }; then
        cargo deny check licenses advisories
    else
        echo "note: $advisory_dir is read-only (sandbox); running offline license check (full advisories check runs in CI)"
        cargo deny --offline check licenses
    fi
else
    echo "note: cargo-deny not installed locally (enforced in CI)"
fi
