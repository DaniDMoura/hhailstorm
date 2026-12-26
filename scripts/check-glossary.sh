#!/usr/bin/env bash
set -euo pipefail

# Mechanical glossary guardrail for unambiguous forbidden synonyms (GLOSSARY.md)
if grep -rnEIi '\b(keymap|layer_?0|layer_?2|magic_fn|dirty_buffer|hardware_slot|hardware_reset|profile_dump|macro_bank|macro_store)\b' \
    crates/ \
    packaging/linux/ \
    packaging/arch/hhailstorm/PKGBUILD \
    packaging/arch/hhailstorm/hhailstorm.install \
    packaging/arch/hhailstorm-bin/PKGBUILD \
    packaging/arch/hhailstorm-bin/hhailstorm.install \
    docs/design/ui-spec.md \
    README.md \
    CHANGELOG.md; then
    echo "error: forbidden GLOSSARY.md synonym found (use canonical terms from GLOSSARY.md)" >&2
    exit 1
fi
