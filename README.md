# Open Hailstorm (`openhailstorm`)

Open-source native Linux desktop configurator for the **Husky Hailstorm 65% ABNT2** mechanical **Keyboard** (`0x4A4C:0xE987`, firmware `WM32W5152,01,KB,EZ,MK69_JLRGB,1.04`).

Built in Rust with `iced 0.14`, single-binary embedded assets, and a strict compile-time + runtime wire opcode allowlist (`0x07`, `0x09`, `0x0A`, `0x0D`, `0x18`, `0x19`) based on live-verified hardware behavior.

<img width="1920" height="1080" src="assets/openhailstorm-demo.png" alt="Open Hailstorm GUI demonstration"/>

## Features

- **Host-owned Profiles & shared Macro Library:** Unlimited named **Profiles** and reusable **Macros** stored atomically as versioned JSON under `$XDG_CONFIG_HOME/openhailstorm/`, with 50-step in-session **Draft** Undo/Redo.
- **5 hardware-truthful screens:**
  - **Iluminação / Lighting:** All 15 verified **Lighting Effects**, `Fixed Color` vs `Rainbow` toggle on animated modes, discrete brightness (`0..=4`) and speed (`0..=4`), inline HSV/Hex color picker, power switch, and debounced **Live Preview** (reverted on **Draft** discard).
  - **RGB per-key / Per-Key RGB:** Interactive 69-key ABNT2 photo-overlay stage (including ISO `Enter`), Paint / Erase / Eyedropper tools, drag-paint/right-drag-erase, `Shift+Click` multi-select, and select-then-color quick zones.
  - **Remapeamento / Key Bindings:** **Base Layer** and **FN Layer** editors covering standard keys, 1–2 modifier combos, `Fn`, 15 verified media keys, 7 mouse actions, **Macro** triggers, and disabled keys, with the 34 firmware-reserved **FN Layer** keys clearly locked read-only.
  - **Macros:** Window-wide keyboard capture, dedicated mouse capture box, `Real` vs `Fixed` delay modes, 62-**Macro Event** hardware limit, plain `u16` big-endian millisecond delays (`0..=9999 ms`), all 4 **Playback Modes**, and deterministic 10-**Macro Slot** packing.
  - **Configurações / Settings:** Verified hardware diagnostics (`0x0D` firmware string, USB ID, `/dev/hidrawN`, **Sync State**, `udev` status with copyable setup command), **Live Preview** toggle, live `pt-BR` / `en-US` language toggle, renderer readout, and confirmation-gated software **Factory Reset**.
- **Profile Bundles:** Self-contained `.openhailstorm.json` export and strict all-or-nothing import with non-destructive **Macro** merging (legacy `.hhailstorm.json` files remain importable via the `.json` filter).
- **Single-instance safety:** Per-user `flock` guard (`$XDG_RUNTIME_DIR/openhailstorm.lock`, falling back to `/tmp/openhailstorm-<uid>.lock`) prevents concurrent USB writes or JSON races.

## Wayland / X11 & Graphics Notes

- **Application identity:** Declares reverse-DNS identity `io.github.danidmoura.openhailstorm` across Wayland `app_id`, `.desktop` `StartupWMClass`, and `hicolor` icons.
- **Window sizing:** Opens at `1360×820` (`1120×680` minimum) in a dark-only obsidian 3-column workspace.
- **Renderer fallback:** Uses `wgpu` GPU-accelerated WGSL shaders by default and falls back automatically to `tiny-skia` CPU rendering on machines without Vulkan/GPU support. You can also force CPU rendering explicitly:
  ```bash
  ICED_BACKEND=tiny-skia openhailstorm
  ```

## Installation

### Manual Tarball Installation (Any Linux Distro)

Download the latest `openhailstorm-v<version>-x86_64-unknown-linux-gnu.tar.gz` and `SHA256SUMS` from [GitHub Releases](https://github.com/DaniDMoura/openhailstorm/releases). Tarballs are built on `ubuntu-22.04` for broad glibc compatibility and ship the self-contained binary, `.desktop` file, `hicolor` icons, `69-openhailstorm.rules`, `LICENSE`, `THIRD_PARTY_LICENSES.md`, `CHANGELOG.md`, and `README.md` (no `install.sh`).

```bash
VERSION=v0.1.3
PKG="openhailstorm-${VERSION}-x86_64-unknown-linux-gnu"

# 1. Verify checksum and extract
sha256sum -c SHA256SUMS
tar -xzf "${PKG}.tar.gz"
cd "${PKG}"

# 2. Install binary, desktop launcher, and icons (system-wide)
sudo install -Dm755 openhailstorm /usr/local/bin/openhailstorm
sudo install -Dm644 io.github.danidmoura.openhailstorm.desktop \
  /usr/local/share/applications/io.github.danidmoura.openhailstorm.desktop
for size in 32 48 64 128 256 512; do
  sudo install -Dm644 "icons/hicolor/${size}x${size}/apps/io.github.danidmoura.openhailstorm.png" \
    "/usr/local/share/icons/hicolor/${size}x${size}/apps/io.github.danidmoura.openhailstorm.png"
done
sudo gtk-update-icon-cache -q -t -f /usr/local/share/icons/hicolor 2>/dev/null || true

# 3. Install udev rule for non-root /dev/hidraw* access
sudo install -Dm644 69-openhailstorm.rules /etc/udev/rules.d/69-openhailstorm.rules
sudo udevadm control --reload-rules
sudo udevadm trigger --subsystem-match=hidraw
```

> **Per-user install:** Replace `/usr/local/bin` and `/usr/local/share` with `~/.local/bin` and `~/.local/share`. The `udev` rule must still live in `/etc/udev/rules.d/`.

### Arch Linux (Local `PKGBUILD` — AUR Coming Soon)

Publishing to the AUR (`openhailstorm-bin` and `openhailstorm`) and packaging for additional distros are planned for a future release. In the meantime, Arch Linux users can build and install locally from the `PKGBUILD` definitions in this repository—both packages install `/usr/lib/udev/rules.d/69-openhailstorm.rules` automatically and reload `udev` when `/run/udev` exists:

```bash
# Prebuilt release binary (openhailstorm-bin) or build from source (openhailstorm)
cd packaging/arch/openhailstorm-bin   # or packaging/arch/openhailstorm
makepkg -si
```

### Printing the `udev` Rule Directly

The binary prints the exact canonical `69-openhailstorm.rules` content without launching the GUI or acquiring the single-instance lock:

```bash
openhailstorm --print-udev-rule | sudo tee /etc/udev/rules.d/69-openhailstorm.rules >/dev/null
sudo udevadm control --reload-rules
sudo udevadm trigger --subsystem-match=hidraw
```

The rule is intentionally prefixed with `69-` so it sorts **before** `73-seat-late.rules`, allowing `systemd-logind` / `elogind` to apply `TAG+="uaccess"` seat ACLs to the logged-in user.

### Non-systemd `GROUP` `udev` Setup

`TAG+="uaccess"` requires `systemd-logind` or `elogind`. On non-systemd systems without `elogind` (for example, `eudev` or `mdev`), replace `TAG+="uaccess"` with a `GROUP` rule matching your distro (commonly `input`) and add your user to that group:

```udev
SUBSYSTEM=="hidraw", ATTRS{idVendor}=="4a4c", ATTRS{idProduct}=="e987", MODE="0660", GROUP="input"
```

```bash
sudo usermod -aG input "$USER"
sudo udevadm control --reload-rules
sudo udevadm trigger --subsystem-match=hidraw
```

Log out and back in so the new group membership takes effect.

## Building from Source

System build dependencies (Debian/Ubuntu names): `pkg-config`, `libudev-dev`, `libxkbcommon-dev`, `libwayland-dev`, `libfontconfig1-dev` (plus `desktop-file-utils` for `.desktop` validation). Rust MSRV is `1.88`.

```bash
cargo build --release --locked --package openhailstorm
./scripts/check.sh
```

### Opt-In Read-Only Physical-Keyboard Smoke Test

Default `cargo test --workspace` never opens `/dev/hidraw*`. Maintainers with a physical **Keyboard** attached can run the double-gated read-only smoke test (`0x0D` firmware query + `0x0A` supported-effects query only; zero mutating writes):

```bash
cargo test -p openhailstorm-hid --features hardware-tests -- --ignored --nocapture
```

## License

- `openhailstorm` is licensed under the [MIT License](LICENSE).
- Bundled fonts (`Inter` and `Spline Sans Mono`, `OFL-1.1`) and permissive third-party Rust crates are attributed in [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).
