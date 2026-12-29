#!/usr/bin/env bash
set -euo pipefail

# Mechanical glossary guardrail for unambiguous forbidden synonyms (GLOSSARY.md)
if grep -rnEIi '\b(keymap|layer_?0|layer_?2|magic_fn|dirty_buffer|hardware_slot|hardware_reset|profile_dump|macro_bank|macro_store)\b' \
    crates/ \
    packaging/linux/ \
    packaging/arch/openhailstorm/PKGBUILD \
    packaging/arch/openhailstorm/openhailstorm.install \
    packaging/arch/openhailstorm-bin/PKGBUILD \
    packaging/arch/openhailstorm-bin/openhailstorm.install \
    docs/design/ui-spec.md \
    README.md \
    CHANGELOG.md; then
    echo "error: forbidden GLOSSARY.md synonym found (use canonical terms from GLOSSARY.md)" >&2
    exit 1
fi
