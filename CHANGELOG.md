# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.3] - 2026-12-28

### Changed

- **Project, GUI, and repository rename (breaking):** Renamed the application, binary, Rust workspace crates, packaging, and repository references from `hhailstorm` / **Husky Hailstorm** to `openhailstorm` / **Open Hailstorm** (factual references to the supported **Husky Hailstorm 65% ABNT2** physical **Keyboard** are preserved):
  - Workspace crates and binary: `openhailstorm`, `openhailstorm-core`, and `openhailstorm-hid`.
  - Reverse-DNS desktop identity and icons: `io.github.danidmoura.openhailstorm`.
  - `udev` rule filename: `69-openhailstorm.rules` (printed by `openhailstorm --print-udev-rule`).
  - XDG config directory: `$XDG_CONFIG_HOME/openhailstorm/` (clean break — existing users can migrate with `mv ~/.config/hhailstorm ~/.config/openhailstorm`).
  - Single-instance lockfile: `$XDG_RUNTIME_DIR/openhailstorm.lock` (fallback `/tmp/openhailstorm-<uid>.lock`).
  - **Profile Bundle** export extension: `.openhailstorm.json` (existing `.hhailstorm.json` **Profile Bundles** remain importable via the `.json` filter).
  - Arch Linux `PKGBUILD` directories renamed to `packaging/arch/openhailstorm` and `packaging/arch/openhailstorm-bin` with `conflicts` covering legacy `hhailstorm` and `hhailstorm-bin` packages.
- Removed the internal `hailstorm-antigravity` theme label from live documentation and `Theme::custom`, renaming it to `"Open Hailstorm"` while keeping the dark-only obsidian palette unchanged.

## [0.1.2] - 2026-12-26

### Changed

- Redesigned the desktop shell and all five screens (**Lighting**, **Per-Key RGB**, **Key Bindings**, **Macros**, and **Settings**) with a borderless 3-level obsidian tonal surface system, uniting the **Keyboard** stage and floating right Inspector inside a single `#050507` panel with recessed cards, borderless pills/toggles, dark scrollbars, and shadow-backed confirmation modals.
- Updated the top header pills with status-tinted monospace **Sync State** badges and split hardware-prefix / **Profile** name readouts, and refined **Keyboard** stage **Key Binding** pills and **FN Layer** lock chips by removing resting `1px` outer border strokes while retaining category accents and hover/selection outlines.
- Updated **Per-Key RGB**, **Key Bindings**, **Macros** (including the mouse capture box and **Macro Event** rows), **Settings**, inline HSV/Hex color picker, and sidebar **Profile** menus to use tiered tonal fill contrast instead of resting border strokes.

### Fixed

- Fixed `tiny-skia` CPU fallback stage layering so the **Keyboard** photo renders underneath key badges, LED glow, and **Physical Key** hover/selection outlines instead of painting over them.

## [0.1.1] - 2026-12-26

### Changed

- Replaced the `io.github.danidmoura.hhailstorm` `hicolor` desktop icon set (`32×32`–`512×512` PNG) with a rounded-squircle photo of the Husky Hailstorm 65% ABNT2 **Keyboard**, embedded the `128×128` icon into the native application window, and removed the legacy `scalable/*.svg` icon from packaging and manual install instructions.
- Consolidated **Keyboard** **Sync State**, exclusive hardware write locking, and **Live Preview** tracking into a unified `KeyboardSync` state machine for consistent status reporting and preview reversion.

### Fixed

- Fixed washed-out `wgpu` colors on Vulkan/Wayland compositors (such as NVIDIA + Hyprland) by disabling `iced`'s `web-colors` feature so `iced_wgpu` selects an sRGB swapchain format instead of linear `Rgba16Float`.
- Fixed sluggishness on the `tiny-skia` CPU fallback renderer by caching unchanged **Keyboard** stage layers (`base`, key badges, and interaction overlays) with `canvas::Cache`.
- Fixed **Factory Reset** busy-state locking parity so window close requests, **Macro** capture shortcuts, zero-`Fn` retries, and editor controls are blocked consistently while a **Factory Reset** is in flight.
- Explicitly release the per-user single-instance `flock` (`LOCK_UN`) on exit to prevent lock retention across child process launches.

## [0.1.0] - 2026-12-25

### Added

#### Lighting & Per-Key RGB

- All 15 firmware-verified **Lighting Effects**, with `Fixed Color` and `Rainbow` color modes on animated effects, discrete brightness (`0..=4`) and animation speed (`0..=4`) controls, and a Lighting power switch.
- Inline HSV/Hex color picker with debounced **Live Preview** on a connected **Keyboard** (automatically reverted when a **Draft** is discarded).
- Interactive 69-**Physical Key** ABNT2 photo-overlay stage (including ISO `Enter`) with Paint, Erase, and Eyedropper tools, drag-paint / right-drag-erase, `Shift+Click` multi-select, Quick Zones, and full **Per-Key Map** **Apply**.

#### Key Bindings & Layers

- **Base Layer** and **FN Layer** editors covering factory defaults, standard keys, 1–2 modifier key combos, `Fn`, 15 verified media keys, 7 mouse actions, **Macro** triggers, and disabled keys.
- Read-only lock indicators on the 34 firmware-reserved **FN Layer** **Physical Keys**.

#### Macros

- Shared **Macro Library** supporting window-wide keyboard capture and a dedicated mouse capture area.
- `Real` and `Fixed` delay modes (`0..=9999 ms`), 62-**Macro Event** hardware limit enforcement, all 4 **Playback Modes** (play once, repeat fixed count, toggle on/off, loop while held), and deterministic 10-**Macro Slot** packing during **Apply**.

#### Profiles & Profile Bundles

- Unlimited host-owned **Profiles** and shared **Macros** stored atomically as versioned JSON under `$XDG_CONFIG_HOME/hhailstorm/`, with resilient storage recovery and 50-step in-session **Draft** Undo/Redo.
- Self-contained `.hhailstorm.json` **Profile Bundle** export and strict all-or-nothing import with non-destructive **Macro** merging.

#### Settings, Hardware & Packaging

- Native Linux desktop application built with `iced 0.14` in the dark `hailstorm-antigravity` theme, featuring a live `pt-BR` / `en-US` language toggle, automatic `wgpu` to `tiny-skia` renderer fallback, and a per-user single-instance `flock` guard.
- Verified USB HID wire protocol allowlist (`0x07`, `0x09`, `0x0A`, `0x0D`, `0x18`, `0x19`), USB hotplug detection, explicit **Sync State** reporting, non-root `/dev/hidraw*` `udev` diagnostics (`hhailstorm --print-udev-rule`), and a confirmation-gated software **Factory Reset**.
- Prebuilt `x86_64-unknown-linux-gnu` release tarball (`.tar.gz` + `SHA256SUMS`) built on `ubuntu-22.04` for broad glibc compatibility, bundling the binary, `.desktop` entry and `hicolor` icons (`io.github.danidmoura.hhailstorm`), `69-husky-hailstorm.rules`, `LICENSE`, `THIRD_PARTY_LICENSES.md`, `CHANGELOG.md`, and `README.md`.
- Arch Linux AUR packaging definitions (`packaging/arch/hhailstorm` and `packaging/arch/hhailstorm-bin`) with automatic `udev` rule installation and reload hooks.

[Unreleased]: https://github.com/DaniDMoura/openhailstorm/compare/v0.1.3...HEAD
[0.1.3]: https://github.com/DaniDMoura/openhailstorm/compare/v0.1.2...v0.1.3
[0.1.2]: https://github.com/DaniDMoura/openhailstorm/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/DaniDMoura/openhailstorm/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/DaniDMoura/openhailstorm/releases/tag/v0.1.0
