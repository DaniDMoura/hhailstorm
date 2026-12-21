# Coding Standards

Judgement-call review reference for `hhailstorm`. Mechanical checks (`rustfmt`, `clippy`, `unsafe_code = "deny"`, `clippy.toml` color-token bans, unambiguous glossary bans, `tiny-skia` tests, `cargo deny`) are enforced by `./scripts/check.sh` and `.github/workflows/ci.yml` — do not duplicate them here.

## Reference Sources

- **Domain vocabulary:** `GLOSSARY.md` — use canonical terms (`Keyboard`, `Physical Key`, `Apply`, `Live Preview`, `Sync State`, `Profile`, `Draft`, `Lighting`, `Lighting Effect`, `Per-Key Map`, `Layer`, `Base Layer`, `FN Layer`, `Key Binding`, `Macro`) and avoid listed forbidden synonyms in code, comments, and UI strings.
- **Architecture & seams:** `docs/adr/0001`–`0005` — preserve the 3-crate boundary (`hhailstorm-core`, `hhailstorm-hid`, `hhailstorm`), `iced 0.14` core only (no `iced_aw`), `VerifiedReport` opcode allowlist, single `HidTransport` seam, and automatic `wgpu` / `tiny-skia` fallback.
- **Visual tokens & UX:** `docs/design/ui-spec.md` — strictly dark-only `hailstorm-antigravity` tokens, `pt-BR`/`en-US` static catalog, and hardware-truthful screens (omit unverified Stitch controls).

## Judgement-Call Rules

1. **Palette & radius consistency:** Derive every UI and canvas color from `theme.rs` tokens (`AG_*`, `STATUS_*`, `BADGE_*`); never reintroduce legacy Stitch hexes (e.g. `#141417`). Follow `ui-spec.md` §1.3 radii (`4px` pills/swatches, `6px` inputs/buttons, `8px` cards/nav, `12px` telemetry/modals, `16px` stage/inspector).
2. **Hardware-truthful LED previews:** Treat `#000000` as unlit (`None`) across all `LightingEffect` previews (`Static`, fixed animated, and `Custom`) so white keycaps never receive black Multiply tinting.
3. **Stateful canvas hygiene:** Reset internal drag/hover state whenever an interactive canvas transitions out of its active mode, and match pointer button release against the active drag button.
4. **No speculative state or abstractions:** Avoid adding unused `App` fields, message variants, helper APIs, or generic message/callback wrappers on single-screen views before a second caller needs them; keep GUI-internal helpers `pub(crate)` or private so `dead_code` catches unused code; split growing modules (e.g., `stage`, `per_key`, `key_bindings`) when distinct responsibilities diverge.
5. **UI test consolidation & real pointer coverage:** Add new `iced_test::Simulator` suites as submodules under `crates/hhailstorm/tests/ui/` reusing `ui/common.rs` (`simulator_for`, `click_and_apply`, `pump_until`, `click_at`, `drag_across`, `stage_key_point`, `click_stage_key`, `setup_connected_app_with_store`) rather than duplicating harness helpers or creating standalone `iced` test binaries. Exercise every interactive `Canvas` screen with real `Simulator` pointer events (`click_at`/`drag_across`) against `App::view()` at least once—not only direct `App::update` calls—so stack overlays and canvas mode transitions are verified end-to-end.
6. **Blocking modals:** Wrap every modal overlay in `iced::widget::opaque`, route every modal through `App::open_modal(ActiveModal)` so active canvas hover/popups/interactive modes and stage overlays clear atomically, and gate background shortcuts and key-capture while any modal is open.
7. **Boundary validation on `Deserialize`:** Enforce domain invariants (layer rules, bounds, macro limits) inside `Deserialize` as well as builders/encoders so malformed persisted or imported JSON fails at load time rather than mid-`Apply`.
