#!/usr/bin/env bash
set -euo pipefail

cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
ICED_BACKEND=tiny-skia ICED_TEST_BACKEND=tiny-skia cargo test --workspace

if cargo deny --version >/dev/null 2>&1; then
    cargo deny check licenses advisories
else
    echo "note: cargo-deny not installed locally (enforced in CI)"
fi
