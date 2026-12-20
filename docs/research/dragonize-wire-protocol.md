# Jieli / WitMod Wire Protocol Research (`dragonize` Primary-Source Reference)

- **Ticket:** [DaniDMoura/hhailstorm#2](https://github.com/DaniDMoura/hhailstorm/issues/2) (part of map [#1](https://github.com/DaniDMoura/hhailstorm/issues/1))
- **Target Hardware:** Husky Hailstorm 65% ABNT2 (`0x4A4C:0xE987`, firmware `WM32W5152,01,KB,EZ,MK69_JLRGB,1.04`, 69 keys, mechanical RGB, no side LED strip)
- **Primary Source Repository:** [`vitormoreiradesenvolvedor/dragonize`](https://github.com/vitormoreiradesenvolvedor/dragonize)
- **Pinned Commit SHA:** `7498dd0d93e1376bdef405a93d074c4ed22f512a` (Release 1.1.47, 2026-12-16)
- **Primary Files Inspected:**
  - [`src/kbd.rs`](https://github.com/vitormoreiradesenvolvedor/dragonize/blob/7498dd0d93e1376bdef405a93d074c4ed22f512a/src/kbd.rs)
  - [`tools/re/fleet/NOTES.md`](https://github.com/vitormoreiradesenvolvedor/dragonize/blob/7498dd0d93e1376bdef405a93d074c4ed22f512a/tools/re/fleet/NOTES.md) (lines 842–971, *"Jieli / Witmod keyboards"*)
  - [`tools/re/fleet/gen_jieli.py`](https://github.com/vitormoreiradesenvolvedor/dragonize/blob/7498dd0d93e1376bdef405a93d074c4ed22f512a/tools/re/fleet/gen_jieli.py)
  - [`src/device.rs`](https://github.com/vitormoreiradesenvolvedor/dragonize/blob/7498dd0d93e1376bdef405a93d074c4ed22f512a/src/device.rs)
  - [`src/model.rs`](https://github.com/vitormoreiradesenvolvedor/dragonize/blob/7498dd0d93e1376bdef405a93d074c4ed22f512a/src/model.rs)
  - Pull requests [#115](https://github.com/vitormoreiradesenvolvedor/dragonize/pull/115) (key remapping & macros), [#118](https://github.com/vitormoreiradesenvolvedor/dragonize/pull/118) (per-key RGB & side strip), and [#123](https://github.com/vitormoreiradesenvolvedor/dragonize/pull/123) (`0x0A` / `0x02` step queries).

> **Provenance caveat:** All Jieli/WitMod protocol code in `dragonize` was reverse-engineered from Windows vendor drivers (Qt executables such as `Redragon K617RGB-MP.exe` + `witmodSdk.dll`) and validated with byte-level unit tests, **not** against live Jieli hardware (`NOTES.md:971`, PRs #115/#118/#123 all explicitly note *"Not tried on hardware"*). For the Husky Hailstorm (`0x4A4C:0xE987`), opcodes `0x0D`, `0x0A`, `0x07`, and `0x09` have already been live-verified in a prior session (see map #1); opcodes `0x18` and `0x19` and any undocumented fields below require controlled hardware verification in ticket #6.

---

## 0. Transport Framing & SDK Opcode Translation

- **USB Interface & Report Size** (`NOTES.md:845-847`, `device.rs:713-716,937-953`):
  - VID/PIDs listed in `witmodSdk.dll` (`supportHidList`): `0x4A4C:0xE987` (JL Keyboard), `0x4A4C:0xE988` (JL Dongle), `0x4A4C:0xE989` (JL USB Keyboard).
  - Control interface: **USB Interface 2** (`mi_02` on Windows; Usage Page `0xFF1B`, Usage `0x0091` on Hailstorm).
  - Packet format: **64-byte HID Output Reports** with **Report ID `0x01`** (using `hidraw` `write()` / Output Reports, not `SET_FEATURE`; `0x06` only on Windows `"col06"` paths).
  - Common 6-byte header: `[0x01, WIRE_CMD, ARG0, ARG1, PKT_INDEX, PAYLOAD_LEN, payload...]`, zero-padded to 64 bytes.
  - Payload length limit (`NOTES.md:849-850`): `witmodSdk.dll` enforces `pkt[5] < 0x3B` (max 58 bytes payload, i.e., `6 + 58 = 64` bytes) for all commands except app command `0x28` (wire `0x20`).
- **Critical App-vs-Wire Command Translation** (`kbd.rs:3795-3807`, `NOTES.md:847-849`):
  - `witmodSdk.dll` (`CWitmodHid_HidWriteBuff`) rewrites byte `1` on every write (`jl_wire`):
    - App `0x00..=0x1B` → **Wire `app + 1`** (`0x01..=0x1C`)
    - App `0x1C..=0x25` → **Wire `app - 0x1C + 0x40`** (`0x40..=0x49`)
    - App `0x26..=0x2C` → **Wire `app - 0x26 + 0x1E`** (`0x1E..=0x24`)
    - App `0x90..=0x95` → **Wire `app - 0x90 + 0x24`** (`0x24..=0x29`)
    - App `0x64..=0x8F` → aliases `0x00..=0x2B` (subtract `0x64`, then apply mapping above)
    - Any other app command is dropped by the SDK.
  - **Safety relevance:** Sending raw app command numbers instead of wire opcodes (for example `0x17` instead of wire `0x18`), or unverified opcodes (`0x47`, `0x0F`, `0x46`, `0x14`), hangs the Jieli MCU (`ETIMEDOUT`) until the USB cable is replugged.

### Summary of Relevant Wire Opcodes (Mechanical Hailstorm)

| Wire Opcode | App Cmd | Direction | Purpose | Hailstorm Applicability |
| :--- | :--- | :--- | :--- | :--- |
| `0x0D` | *(direct)* | Query → Reply | Firmware info CSV (`r[6..]`, first token = firmware name) | Live-verified (`WM32W5152,01,KB,EZ,MK69_JLRGB,1.04`) |
| `0x0A` | `0x09` | Query → Reply | Supported main-key `ledType` IDs + `speed` & `bright` step counts | Live-verified (14 effects, steps `0..=4`) |
| `0x02` | `0x01` | Query → Reply | Supported side-strip `ledType` IDs + step counts | Not applicable (no side strip; returns empty if queried) |
| `0x07` | `0x06` | Write-only | Set main-key lighting mode & parameters (no commit packet) | Live-verified |
| `0x08` | `0x07` | Write-only | Set side-strip lighting (`LEN = 0x0D`) | Not applicable (no side strip) |
| `0x09` | `0x08` | Write-only | Upload 6×22 (132-slot) per-key RGB map (8 packets) | Live-verified (followed by `0x07` with `type=10, ms=0`) |
| `0x18` | `0x17` | Write-only | Upload 6×22 (132-entry) keymap layer (10 packets/layer) | Needs safe verification in #6 |
| `0x19` | `0x18` | Write + ACK | Upload/clear 256-byte macro slot `0..=9` (5 packets/slot, ACK `r[1]==0x19`) | Needs safe verification in #6 |
| `0x21`, `0x22`, `0x24`, `0x25`, `0x26` | `0x29`, `0x2A`, `0x90`, `0x91`, `0x92` | Read/Write | Magnetic Hall-Effect (`HE`) switches only (travel, DKS/MT/TGL, SnapTap, axial, dead zones) | **Do NOT send** — mechanical board (no `"HE"` in firmware) |

---

## 1. Lighting Effects (`0x0A` / `0x07`)

### 1.1 Capability Query (`0x0A`, `FUN_00485bb0` / `FUN_00487cc0`)

- **Request** (`kbd.rs:3615-3628`): `[0x01, 0x0A, 0x00, ...]` (64 bytes). Drain stale input reports with `read_report(0)` before sending; read up to 4 reports with 300 ms timeout until `r.len() > 6 && r[1] == 0x0A`.
- **Response Parsing** (`kbd.rs:3573-3611`, `kbd.rs:5290-5312`, `NOTES.md:900-909`):
  - Starting at `r[6]`, consecutive bytes are supported `ledType` IDs until a sentinel byte **`0xA5` or `0x5A`** (note: the parser skips multiple consecutive sentinel bytes such as `[..., 0xA5, 0x5A, speed_count, bright_count]`, see unit test `kbd.rs:5292`).
  - Immediately after the sentinel byte(s):
    - **First byte = `speed` interval count** (slider max position; positions are `0..=speed_count`)
    - **Second byte = `bright` interval count** (slider max position; positions are `0..=bright_count`)
  - If either count is `0`, the Windows driver leaves that slider unchanged from its initial built count of `5` (`0..=5`, `kbd.rs:303-315`, `NOTES.md:905-906`).
  - On Hailstorm, `0x0A` reports 14 effect IDs `[2, 1, 3, 9, 4, 0, 14, 15, 6, 7, 11, 12, 16, 8]` and step counts `4` (steps `0..=4`, i.e., 5 levels each).

### 1.2 Lighting Write Packet (`0x07`, `FUN_004e3af0`)

64-byte Output Report (`kbd.rs:4209-4234`, `kbd.rs:5267-5285`, `NOTES.md:892-899`):

| Byte(s) | Field | Value / Encoding | Notes & Source |
| :--- | :--- | :--- | :--- |
| `0` | Report ID | `0x01` | Fixed (`kbd.rs:4215`) |
| `1` | Wire Opcode | `0x07` | App cmd `0x06` → wire `0x07` (`NOTES.md:892`) |
| `2..=4` | Reserved | `0x00, 0x00, 0x00` | Fixed (`kbd.rs:4215`) |
| `5` | Payload Length | `0x0E` (14) | Covers `p[6..20]` (`kbd.rs:4215`) |
| `6` | `type` (`ledType`) | Effect ID (`u8`) | Raw `ledType` (`gen_jieli.py:128` stores `hw = ledType + 1`, `jl_light` sends `hw - 1`, `kbd.rs:4220`) |
| `7` | `bright` | `0..=bright_count` | 0-based slider position (`ledBrightness - 1`); `0..=4` on Hailstorm (`kbd.rs:4221`, `NOTES.md:907-908`) |
| `8` | `speed` | `0..=speed_count` | 0-based slider position (`ledSpeed - 1`); `0..=4` on Hailstorm (`kbd.rs:4222`, `NOTES.md:907-908`) |
| `9` | `R` | `0x00..=0xFF` | Red channel (`ledModeR`, `kbd.rs:4223`) |
| `10` | `G` | `0x00..=0xFF` | Green channel (`ledModeG`, `kbd.rs:4224`) |
| `11` | `B` | `0x00..=0xFF` | Blue channel (`ledModeB`, `kbd.rs:4225`) |
| `12` | `dir` (`ledDirection`) | `0x00` in `dragonize` | Field exists in WitMod struct (`NOTES.md:893-894`), default `0`; `dragonize` always sends `0x00` (`kbd.rs:4226`) and does not decode per-effect direction values. |
| `13` | `modeType` (`ledModeType`) | `0x00` in `dragonize` | Always `0x00` (`kbd.rs:4227`); meaning not decoded in `dragonize`. |
| `14` | `on` (`ledOpenOrClose`) | `0x01` in `dragonize` | Always `0x01` (`kbd.rs:4228`, `NOTES.md:898`). |
| `15` | `update` (`ledUpdate`) | `0x00` in `dragonize` | Always `0x00` (`kbd.rs:4229`, `NOTES.md:899`: *"meaning not found"*). |
| `16` | `colourful` | `0x00` or `0x01` | `0x01` = rainbow/multi-color; `0x00` = fixed RGB from `p[9..12]`. Forced `0x00` for `Static (0)` and `Custom (10)` (`kbd.rs:4217,4230`, `NOTES.md:896`). |
| `17..=61` | Zero padding | `0x00` | `p[17]` is an undecoded extra int `X` in the driver struct (`NOTES.md:893,895`), left `0x00`. |
| `62..=63` | `ms` | `u16` **big-endian** `[ms_hi, ms_lo]` | `(unix_epoch_ms & 0xFFFF)` for standard effects; **`0x00, 0x00` for `Custom (10)`** after `0x09` upload (`kbd.rs:2562-2571,4232`, `NOTES.md:893,913-914`). |

- **Commit & delay:** No separate commit packet; no ACK is awaited. `dragonize` sleeps **30 ms** after sending `0x07` (`kbd.rs:2572-2575`).
- **Driver default lighting item** (`FUN_00498a80`, `NOTES.md:895-896`, `kbd.rs:5277-5281`): `type = 2 (Wave)`, `bright = 2` (driver 1-based `3`), `speed = 2` (driver 1-based `3`), `RGB = (0xFF, 0x00, 0x00)`, `dir = 0`, `colourful = 1`.

### 1.3 Complete Effect Table (Hailstorm `0x0A` IDs + `10 = Custom`)

Effect names come from `gen_jieli.py:24-27` (`FUN_004e5880` `"LightsConfig->NextItem"`) and `NOTES.md:896-898,915-916`. Parameter support flags come from `gen_jieli.py:128`: `light = True`, `speed = c not in (0, 0x0a)`, `color = c != 0x0a`, `random (colourful) = c not in (0, 0x0a)`.

| Effect ID (Dec / Hex) | Human-Readable Name (`dragonize` / WitMod) | In Hailstorm `0x0A`? | `bright` (`p[7]`) | `speed` (`p[8]`) | `R/G/B` (`p[9..12]`) | `colourful` (`p[16]`) | `dir` (`p[12]`) | `ms` (`p[62..64]`) |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :--- |
| `0` / `0x00` | **Static** | Yes | Yes (`0..=4`) | No | Yes | No (forced `0`) | `0` | Epoch `u16` BE |
| `1` / `0x01` | **Breath** | Yes | Yes (`0..=4`) | Yes (`0..=4`) | Yes | Yes (`0`/`1`) | `0` | Epoch `u16` BE |
| `2` / `0x02` | **Wave** *(driver default)* | Yes | Yes (`0..=4`) | Yes (`0..=4`) | Yes | Yes (`0`/`1`) | `0` *(verify `dir` in #6)* | Epoch `u16` BE |
| `3` / `0x03` | **Neon** | Yes | Yes (`0..=4`) | Yes (`0..=4`) | Yes\* | Yes (`0`/`1`) | `0` | Epoch `u16` BE |
| `4` / `0x04` | **Radar** | Yes | Yes (`0..=4`) | Yes (`0..=4`) | Yes | Yes (`0`/`1`) | `0` *(verify `dir` in #6)* | Epoch `u16` BE |
| `6` / `0x06` | **Reactive** | Yes | Yes (`0..=4`) | Yes (`0..=4`) | Yes | Yes (`0`/`1`) | `0` | Epoch `u16` BE |
| `7` / `0x07` | **Aurora** | Yes | Yes (`0..=4`) | Yes (`0..=4`) | Yes | Yes (`0`/`1`) | `0` *(verify `dir` in #6)* | Epoch `u16` BE |
| `8` / `0x08` | **Ripple** | Yes | Yes (`0..=4`) | Yes (`0..=4`) | Yes | Yes (`0`/`1`) | `0` | Epoch `u16` BE |
| `9` / `0x09` | **Twinkle** | Yes | Yes (`0..=4`) | Yes (`0..=4`) | Yes | Yes (`0`/`1`) | `0` | Epoch `u16` BE |
| `10` / `0x0A` | **Custom** *(Per-Key RGB)* | No *(added by driver)* | Yes (`0..=4`) | No | No *(via `0x09`)* | No (forced `0`) | `0` | **`0x0000`** |
| `11` / `0x0B` | **Cross** | Yes | Yes (`0..=4`) | Yes (`0..=4`) | Yes | Yes (`0`/`1`) | `0` | Epoch `u16` BE |
| `12` / `0x0C` | **Speed Respond** | Yes | Yes (`0..=4`) | Yes (`0..=4`) | Yes | Yes (`0`/`1`) | `0` | Epoch `u16` BE |
| `14` / `0x0E` | **Auto Ripple** | Yes | Yes (`0..=4`) | Yes (`0..=4`) | Yes | Yes (`0`/`1`) | `0` | Epoch `u16` BE |
| `15` / `0x0F` | **Striation** | Yes | Yes (`0..=4`) | Yes (`0..=4`) | Yes | Yes (`0`/`1`) | `0` *(verify `dir` in #6)* | Epoch `u16` BE |
| `16` / `0x10` | **Fireworks** | Yes | Yes (`0..=4`) | Yes (`0..=4`) | Yes | Yes (`0`/`1`) | `0` | Epoch `u16` BE |

- **Excluded IDs present in WitMod driver:**
  - `5` (`0x05`) = **Snake** (`gen_jieli.py:25`) — **not** reported by Hailstorm `0x0A`.
  - `100` (`0x64`) = **Musical Rhythm** (`NOTES.md:916`, `gen_jieli.py:28`) — PC-streamed audio, out of scope for v1.
- **\*Parameter nuance in `dragonize`:** `gen_jieli.py:128` sets `color = (c != 0x0A)` and `random = (c not in (0, 0x0A))` uniformly across all animated modes rather than decoding per-effect color/direction enablement from the Qt UI. In particular, whether `Neon (3)` ignores static `R/G/B` when `colourful = 0`, whether directional modes (`Wave`, `Radar`, `Aurora`, `Striation`) respond to `dir = 1` (or `0..3`), and whether `on = 0` (`p[14]`) powers off LEDs independently of `bright = 0`, are **not documented in `dragonize`** and can be safely checked via `0x07` in ticket #6.

---

## 2. Key Remapping (`0x18`)

### 2.1 Matrix Dimensions, Layers, and 10-Packet Layout (`FUN_004a0120` / `FUN_004b1170`)

- **Table geometry** (`kbd.rs:4321-4322,4450`, `NOTES.md:864-866`, `gen_jieli.py:37-57`):
  - **6 rows × 22 columns = 132 entries** (`pos = row * 22 + col`, `0..132`), matching `EveryKeyInfo_Row01..06` in WitMod `KeyInfo_*.config`. (`Row00` is the side strip on boards that have one; `Row07` ISO/JIS extras are outside the 6×22 table.)
  - Each entry is **4 bytes** → `132 × 4 = 528` bytes per layer.
- **10 packets per layer** (`kbd.rs:4481-4488,5351-5356`, `NOTES.md:865-866`):
  - Header: `[0x01, 0x18, LAYER, 0x00, N, LEN]` (app cmd `0x17` → wire `0x18`).
  - Packets `N = 0..=8` (9 packets): **14 entries** per packet → `LEN = 0x38` (56 bytes), covering positions `14*N .. 14*N + 14` (`0..126`). Bytes `62..64` are `0x00`.
  - Packet `N = 9` (10th packet): **6 entries** → `LEN = 0x18` (24 bytes), covering positions `126..132`. Bytes `30..64` are `0x00`.
  - Checksum / total: `9 × 56 + 24 = 528` bytes (`132 × 4`).
- **ACK & timing** (`kbd.rs:4308,4505-4508`, `NOTES.md:866`):
  - **No ACK is waited for.** `dragonize` sleeps **10 ms** after each `0x18` packet.
- **Layers sent on Apply** (`kbd.rs:4447-4456`, `NOTES.md:866-867`):
  - **`LAYER = 0x00`**: Base layer (normal keymap).
  - **`LAYER = 0x02`**: FN layer (active while holding Fn).
  - **No other layers** (`LAYER = 0x01`, `0x03`, etc.) are documented anywhere in `dragonize` (`src/kbd.rs` or `NOTES.md`).
  - **Critical layer-fill rule:** Both layers are sent in full (all 132 positions) on every Apply (`LAYER = 0` first, then `LAYER = 2`).
    - Unused matrix positions (no physical key) are sent as `[0x00, 0x00, 0x00, 0x00]` (note: K714/K721 rotary knob positions `0x10..=0x15` have fixed defaults in `kbd.rs:4421-4425`, irrelevant to Hailstorm).
    - **Unbound physical keys on BOTH `LAYER = 0` and `LAYER = 2` are sent as their default unbound entry (`[0x00, Dec, 0x00, 0x00]`, or `[0x01, 0x00, 0x00, 0x00]` for Fn)** — NOT zeros (`kbd.rs:4305-4306,4451-4456`, `NOTES.md:866-867`). Sending `[0, 0, 0, 0]` for a physical key **disables** that key!
    - *(Note: `dragonize` only exposes Base layer editing in its UI and always sends `LAYER = 2` filled with each key's default unbound `Dec`; the Windows WitMod driver populates `LAYER = 2` from the profile's FN layer and falls back to each key's default `Dec` where nothing is bound on FN.)*

### 2.2 4-Byte Entry Encoding `[b0, b1, b2, b3]`

All entries below are wire byte order `[b0, b1, b2, b3]` (stored as little-endian `u32` in `kbd.rs:686-734`; see also `NOTES.md:867-880`, `gen_jieli.py:60-70`, and unit tests `kbd.rs:5316-5340`):

| Binding Kind | WitMod XML `operateType` | Wire Bytes `[b0, b1, b2, b3]` | Exact Rules & Limits |
| :--- | :---: | :--- | :--- |
| **Standard HID Key** (incl. bare modifier `0xE0..=0xE7`) | `0` | `[0x00, hid_usage, 0x00, 0x00]` | Standard USB HID Keyboard/Keypad Page (`0x07`) usage `u8` (e.g., `0x04 = A`, `0x29 = Esc`, `0x39 = CapsLock`, `0x64 = IntlBackslash`, `0x87 = IntlRo`, `0xE0..=0xE7 = LCtrl..RGui`). Unbound layout `Dec > 0xFE` is capped to `0xFF` (`gen_jieli.py:67`, `NOTES.md:868`). |
| **Fn Key** | `0` (`value = -10`) | `[0x01, 0x00, 0x00, 0x00]` | Written both for the physical Fn key's default (`Dec = -10`) and when remapping any key to Fn (`kbd.rs:710`, `gen_jieli.py:65-66`, `NOTES.md:869,871-872`). |
| **Disabled Key** | `5` | `[0x00, 0x00, 0x00, 0x00]` | Identical to an empty matrix slot (`kbd.rs:711`, `NOTES.md:878-879`). |
| **Modifier + Key Combo (1 mod)** | `2` / `9` | `[0x13, mod1, key_usage, 0x00]` | `mod1` ∈ `0xE0..=0xE7` (`FUN_004b1580` / `FUN_004b17d0`, `kbd.rs:700-704`). Example: `Ctrl+C` → `[0x13, 0xE0, 0x06, 0x00]` (`kbd.rs:5321`). |
| **Modifier + Key Combo (2 mods)** | `2` / `9` | `[0x13, mod1, mod2, key_usage]` | `mod1 < mod2` ∈ `0xE0..=0xE7`, lowest modifier bit first (`kbd.rs:701-704`). Example: `Ctrl+Shift+Esc` → `[0x13, 0xE0, 0xE1, 0x29]` (`kbd.rs:5322`). **Hard limit: max 2 modifiers** (3+ modifiers cannot fit in 4 bytes, `kbd.rs:705,5323`). |
| **Media / Consumer Key** | `3` | `[0x07, media_code, 0x00, 0x00]` | Uses WitMod's 1-byte `media_code` table (`FUN_004b1390`), **not** raw 16-bit HID Consumer usages — see table below (`kbd.rs:692-695,708`). |
| **Mouse Button** | `4` | `[0x12, 0x00, btn_mask, 0x00]` | `FUN_004b14e0`: `0x01` = Left, `0x02` = Right, `0x04` = Middle, `0x08` = Back, `0x10` = Forward (`kbd.rs:690-691,709,5327-5328`). |
| **Mouse Wheel** *(in WitMod, not in `dragonize` UI)* | `4` | `[0x12, 0x01, dir, 0x00]` | `FUN_004b14a0`: `dir = 0x01` (wheel up), `0xFF` (wheel down) (`NOTES.md:878`). |
| **Macro Trigger** | `1` | `[0x10, key_dec, slot, 0x00]` | `slot` ∈ `0..=9` assigned sequentially across `layer=0` then `layer=2`; `key_dec` = the physical key's unbound `Dec` (`u8`, e.g., `0x04` for A; `0xF6` for Fn `-10`; `0x7F/0x80/0x81/0xD7` for special consumer defaults, `kbd.rs:4429-4440,4474-4476`, `NOTES.md:872`). |
| **Unnamed Special (`value = -20`)** | `0` (`value = -20`) | `[0x14, 0x00, 0x00, 0x00]` | Noted in `NOTES.md:872` alongside `value = -10` (Fn); purpose not identified by `dragonize`. |
| **Other WitMod System / Lighting** | `6..=8`, `0x13..=0x32` | `[0x16, 0x00, 0x00, x]`, `[0x02..=0x0D, ...]`, `[0x11, ...]`, `[0x17..=0x1A, ...]` | Lighting/system functions noted in `NOTES.md:879-880` (e.g., knob entries `[0x02, 0x02, 0, 0]`, `[0x03, 0x01, 0, 0]`, `[0x03, 0x00, 0, 0]` in `kbd.rs:4422`; `[0x17, adv_slot, 0, 0]` is HE-only DKS/MT/TGL in `kbd.rs:4465`). |

#### WitMod Multimedia / Consumer Table (`JL_MEDIA`, `kbd.rs:692-695`, `NOTES.md:874-877`)

| WitMod `media_code` (`b1`) | Wire Entry | HID Consumer Usage (Page `0x0C`) | Function |
| :---: | :--- | :---: | :--- |
| `0x10` | `[0x07, 0x10, 0x00, 0x00]` | `0x00E9` | Volume + *(also default for layout `Dec = 0x80`)* |
| `0x11` | `[0x07, 0x11, 0x00, 0x00]` | `0x00EA` | Volume - *(also default for layout `Dec = 0x81`)* |
| `0x12` | `[0x07, 0x12, 0x00, 0x00]` | `0x00E2` | Mute *(also default for layout `Dec = 0x7F`)* |
| `0x13` | `[0x07, 0x13, 0x00, 0x00]` | `0x00CD` | Play / Pause |
| `0x14` | `[0x07, 0x14, 0x00, 0x00]` | `0x00B5` | Next Track |
| `0x15` | `[0x07, 0x15, 0x00, 0x00]` | `0x00B6` | Previous Track |
| `0x16` | `[0x07, 0x16, 0x00, 0x00]` | `0x00B7` | Stop |
| `0x17` | `[0x07, 0x17, 0x00, 0x00]` | `0x0183` | Media Player |
| `0x20` | `[0x07, 0x20, 0x00, 0x00]` | `0x0221` | Search |
| `0x21` | `[0x07, 0x21, 0x00, 0x00]` | *(unmapped in `dragonize`)* | Noted at end of `FUN_004b1390` (`NOTES.md:877`) |
| `0x23` | `[0x07, 0x23, 0x00, 0x00]` | `0x0223` | Browser / Home |
| `0x30` | `[0x07, 0x30, 0x00, 0x00]` | `0x0192` | Calculator |
| `0x32` | `[0x07, 0x32, 0x00, 0x00]` | `0x0194` | My Computer *(also default for layout `Dec = 0xD7`)* |
| `0x34` | `[0x07, 0x34, 0x00, 0x00]` | `0x018A` | Email |
| `0x38` | `[0x07, 0x38, 0x00, 0x00]` | `0x006F` | Display Brightness + |
| `0x39` | `[0x07, 0x39, 0x00, 0x00]` | `0x0070` | Display Brightness - |

*(Web Back `0x224`, Web Forward `0x225`, Web Stop `0x226`, Web Refresh `0x227`, and Favorites `0x22A` are **not** in `FUN_004b1390` and are rejected by `dragonize`, `kbd.rs:5326`.)*

### 2.3 `Magic Fn` (CapsLock / Fn) Behavior

- **Primary-source finding:** `dragonize` contains **no reference to "Magic Fn"** (nor any CapsLock-as-tap/Fn-as-hold toggle opcode) anywhere in `src/kbd.rs`, `src/ui.rs`, `tools/re/fleet/NOTES.md`, or `tools/re/fleet/gen_jieli.py`.
- **What `dragonize` DOES establish:**
  1. Any physical key — including **CapsLock** (`Dec = 0x39`) — can be remapped on `LAYER = 0` to pure **`Fn`** (`[0x01, 0x00, 0x00, 0x00]`, `kbd.rs:710`), turning CapsLock into a dedicated Fn key (at the cost of CapsLock unless CapsLock is moved elsewhere or placed on `LAYER = 2`).
  2. `NOTES.md:871-872` records an unnamed key binding `value = -20 → [0x14, 0x00, 0x00, 0x00]` directly beside `value = -10 → [0x01, 0x00, 0x00, 0x00]` (`Fn`), as well as unenumerated `operateType = 0x13..=0x32` system/lighting codes. Whether `[0x14, 0x00, 0x00, 0x00]` is an alternate Fn / Magic Fn / layer key is **not decoded in `dragonize`**.
  3. Mod-Tap (`JlAdv::Mt`, app `0x2A` → wire `0x22`, `kbd.rs:3699-3701`) is **exclusive to magnetic Hall-Effect (`HE`) firmwares** (`kbd.rs:290-294`) and cannot be assumed to exist on the mechanical Hailstorm (`MK69_JLRGB`).
- **Implication for `hhailstorm`:** Unless the official Husky Hailstorm Windows software or ticket #6 hardware testing reveals a dedicated Magic Fn opcode or `[0x14, 0, 0, 0]` behavior, v1 can safely support remapping CapsLock → `Fn` (`[0x01, 0x00, 0x00, 0x00]`) using the verified `0x18` table, and should not invent an unverified Magic Fn opcode (recall safety invariant: unverified opcodes can hang the MCU).

---

## 3. Macros (`0x19`)

### 3.1 256-Byte Block Structure (`FUN_004b19d0`, `kbd.rs:4310-4413`, `NOTES.md:881-889`)

- **Slots:** **10 onboard macro slots** (`SLOT = 0..=9`, `JL_MACRO_SLOTS = 10`, `kbd.rs:4323`).
- **Block size:** **256 bytes (`0x100`)** per slot = **8-byte header** + **248 bytes (`0xF8`) of events** (`kbd.rs:4324-4326,4382`).
- **Maximum events per macro:** **`62` events** (`0xF8 / 4 = 62`, `JL_MACRO_EVENTS = 62`). Macros with `0` events or `> 62` events are rejected (`kbd.rs:4369`).

#### 8-Byte Header (`b[0..8]`, `kbd.rs:4385-4391`, `NOTES.md:882-883`)

| Offset | Value | Meaning |
| :---: | :--- | :--- |
| `0` | `0x00` | Reserved / zero |
| `1` | `mode - 1` | Playback mode (0-based):<br>• `0x00` (mode 1): **Play once** (`repeat = 1`)<br>• `0x01` (mode 2): **Repeat N times** (`repeat = loops.clamp(2, 255)`)<br>• `0x02` (mode 3): **Toggle** — loop until key pressed again (`repeat = 1`)<br>• `0x03` (mode 4): **While held** — loop while key is held (`repeat = 1`) |
| `2` | `0x00` | Reserved / zero |
| `3` | `(events.len() * 4) as u8` | Total event byte count (`4..=248`, i.e., `0x04..=0xF8`) |
| `4` | `0x00` | Reserved / zero |
| `5` | `repeat` | Loop count (`1..=255`; `1` for modes 1, 3, 4; `2..=255` for mode 2) |
| `6..=7` | `0x00, 0x00` | Reserved / zero |

#### 4-Byte Event Record (`b[8 + 4*i .. 12 + 4*i]`, `kbd.rs:4338-4377`, `NOTES.md:883-887`)

`[code, type, wait_hi, wait_lo]`:

1. **`code` (`e[0]`):**
   - **Keyboard event:** Standard USB HID Keyboard/Keypad Usage ID (Page `0x07`, e.g., `0x04 = A`, `0xE0 = LCtrl`, `device.rs:65-169`, `kbd.rs:4366`).
   - **Mouse event:** Bitmask **`0x01` = Left**, **`0x02` = Right**, **`0x04` = Middle** (`kbd.rs:4353,4365`, `NOTES.md:884-885`). Mouse Back/Forward and wheel are **not** supported in Jieli macros.
2. **`type` (`e[1]`):** `(is_down << 4) | is_mouse`:
   - `0x10` = Keyboard key **Down** (press)
   - `0x00` = Keyboard key **Up** (release)
   - `0x11` = Mouse button **Down** (press)
   - `0x01` = Mouse button **Up** (release)
3. **`[wait_hi, wait_lo]` (`e[2..4]`):** Delay in milliseconds **after** this event (before the next event; last event normally `0` unless trailing delay is specified). Consecutive delays are summed; a leading delay before the first key/mouse event is invalid (`kbd.rs:4357-4359`).
   - **CRITICAL HYBRID BINARY / BCD ENCODING (`jl_delay`, `kbd.rs:4338-4348,5390-5392`, `NOTES.md:886-887`):**
     - Clamped to `[0, 9999]` ms (`ms.min(9999)`).
     - **`0..=255` ms (`ms < 0x100`):** Plain binary `[0x00, ms as u8]`!
       - `0 ms` → `[0x00, 0x00]`
       - `20 ms` → `[0x00, 0x14]`
       - `255 ms` → `[0x00, 0xFF]`
     - **`256..=9999` ms (`ms >= 0x100`):** Packed BCD — decimal digits parsed as hexadecimal (upper 1–2 digits in `wait_hi`, lower 2 digits in `wait_lo`)!
       - `256 ms` → `[0x02, 0x56]`
       - `300 ms` → `[0x03, 0x00]`
       - `1234 ms` → `[0x12, 0x34]`
       - `9999 ms` → `[0x99, 0x99]`

### 3.2 5-Packet Chunking & Unused Slot Clearing (`kbd.rs:4396-4413,4491-4494`)

- Header: `[0x01, 0x19, SLOT, 0x00, N, LEN]` (app cmd `0x18` → wire `0x19`), `SLOT ∈ 0..=9`, `N ∈ 0..=4`:

| Packet `N` | Block Offset | `LEN` (Hex / Dec) | Payload Contents | Trailing Zero Pad |
| :---: | :---: | :---: | :--- | :--- |
| `0` | `0x00` (0) | `0x3A` (58) | 8-byte header + first 50 (`0x32`) event bytes | None (`6 + 58 = 64`) |
| `1` | `0x3A` (58) | `0x3A` (58) | Block bytes `58..116` | None (`6 + 58 = 64`) |
| `2` | `0x74` (116) | `0x3A` (58) | Block bytes `116..174` | None (`6 + 58 = 64`) |
| `3` | `0xAE` (174) | `0x3A` (58) | Block bytes `174..232` | None (`6 + 58 = 64`) |
| `4` | `0xE8` (232) | `0x18` (24) | Block bytes `232..256` | `p[30..64]` = `0x00` |

- **Interleaving with `0x18` (`kbd.rs:4467-4477,5379-5380`, `NOTES.md:872-873`):** As the matrix is scanned (`layer=0` then `layer=2`), whenever a macro-bound key is encountered, its 5× `0x19` packets are sent **immediately before** the `0x18` packet containing that key's `[0x10, dec, slot, 0x00]` entry.
- **Unused slot clearing (`kbd.rs:4491-4494,5360-5366`, `NOTES.md:888-889`):** After all 20× `0x18` packets (both layers) finish, sleep **400 ms**, then clear every remaining slot `s ∈ used_slots..10` by sending the exact same 5 packet headers (`LEN = 0x3A × 4`, then `0x18`) with **all-zero payload bytes**, waiting for ACK on each packet.

### 3.3 ACK Handling (`FUN_004b26f0`, `kbd.rs:4509-4522`, `NOTES.md:887-888`)

Every `0x19` packet (both writes and slot clears) follows this exact retry/ACK loop:

1. Up to **4 attempts** (`0..4`):
   - Drain any queued input reports with non-blocking `read_report(0)` until `None`.
   - Write the 64-byte `0x19` output report.
   - Poll input reports until a **100 ms** deadline elapses:
     - If `r.len() > 1 && r[1] == 0x19`: ACK matched → stop retrying and proceed to next packet.
     - If another report arrives (`r[1] != 0x19`): discard and continue polling until deadline.
     - If `read_report` returns `None` (timeout): proceed to next send attempt.
2. **Error-handling note:** In `dragonize` (`kbd.rs:4510-4521`), if all 4 attempts time out without an ACK, the loop exits silently without returning `Err`. For `hhailstorm`, returning an explicit `Err` (or warning) when all 4 retries miss ACK is safer so failed macro flashes are never silently swallowed.

---

## 4. Onboard State, Readback, Custom RGB Slots, Profiles & Caveats

### 4.1 Strictly Write-Only Configuration

- **Lighting (`0x07`), per-key RGB (`0x09`), keymaps (`0x18`), and macros (`0x19`) are strictly write-only** (`kbd.rs:282,317-319,2224-2226`, `NOTES.md:969-970`, PR #118).
- There is **no Jieli/WitMod opcode** in `dragonize` to read back active lighting settings, per-key RGB colors, keymap layers, or stored macros.
- **Only read-only metadata queries apply to mechanical Jieli boards:**
  - `0x0D`: firmware info string (`kbd.rs:3549-3571`).
  - `0x0A`: main-key supported `ledType` list + speed/brightness step counts (`kbd.rs:3597-3636`).
  - `0x02`: side-strip supported `ledType` list + step counts (`kbd.rs:3613-3637`; empty/unused on Hailstorm).
  - *(Readback opcodes `0x21` SUB `4/5/9/10`, `0x24` ask `2`, `0x25` ask `0/2`, and `0x26` ask `0` exist exclusively for magnetic Hall-Effect `HE` boards — see `NOTES.md:924-965` and `kbd.rs:3647-4150` — and must NOT be sent to the mechanical Hailstorm.)*
- **Design consequence:** Local profiles on disk are the **single source of truth**. Connecting the keyboard can only identify firmware (`0x0D`) and capabilities (`0x0A`); it cannot populate or diff current keyboard state.

### 4.2 `0x09` Per-Key Custom RGB Slots (`SLOT` Byte `p[2]`)

- **Packet format (`FUN_004e1cd0` → `FUN_004e2380`, app `0x08` → wire `0x09`, `kbd.rs:4236-4255`, `NOTES.md:910-916`):**
  - `[0x01, 0x09, SLOT, 0x00, N, LEN, R0, G0, B0, ...]`
  - 8 packets covering all `6 × 22 = 132` matrix positions (`pos = row * 22 + col`, 3 bytes RGB each = 396 bytes):
    - `N = 0..=6`: 18 keys × 3 bytes → `LEN = 0x36` (54 bytes).
    - `N = 7`: 6 keys × 3 bytes → `LEN = 0x12` (18 bytes); bytes `24..64` are `0x00`.
  - No ACK awaited. `dragonize` sleeps **2 ms** after each `0x09` packet, then **5 ms** (`Sleep(5)` from `FUN_004e1cd0`), then sends `0x07` with `type = 10`, `colourful = 0`, `ms = 0x0000` (`kbd.rs:2564-2575`, `NOTES.md:913-914`).
- **Multi-slot support (`SLOT = 0..=4`):**
  - `NOTES.md:914-915` and `kbd.rs:4238` confirm that `p[2]` (`SLOT`) carries the WitMod XML `customLed` index **`0..=4`** (5 schemes per profile in the Windows app: `0` *"Alphabets"*, `1` *"WASD+Arrows"*, `2..=4` *"Custom 1..3"*).
  - However, `dragonize` hardcodes `SLOT = 0` (`kbd.rs:4250`), and the `0x07` lighting packet has **no documented custom-slot selector byte** (unless `modeType` at `p[13]` or `update` at `p[15]` plays that role, which `dragonize` did not decode).
  - Therefore, whether Hailstorm firmware retains 5 independent onboard custom lighting slots (`0..=4`) or simply displays whichever slot was last uploaded / uses `SLOT = 0` is **unverified in `dragonize`** (safe to test with `0x09` in ticket #6 if multi-slot onboard custom RGB is wanted; otherwise `SLOT = 0` is already live-verified on Hailstorm).

### 4.3 Multiple Onboard Hardware Profiles

- **Not supported by the wire protocol.** None of `0x07`, `0x09`, `0x18`, or `0x19` carry a profile index (`gen_jieli.py:132` sets `pro = 0`; `kbd.rs:2561-2592`).
- Both the WitMod Windows app and `dragonize` implement multiple profiles purely on the host (saved files on disk); switching profiles performs a full Apply overwriting the keyboard's single active onboard memory bank (`NOTES.md:969-970`).

### 4.4 Full Apply Sequence, Timing & Safety Caveats

Complete Jieli Apply sequence from `kbd.rs:2561-2592,4443-4527`:

1. **Per-Key RGB (only if active mode is `10 = Custom`):**
   - Send 8× `0x09` packets (`N = 0..=7`), sleeping **2 ms** after each.
   - Sleep **5 ms**, set `ms = 0`.
2. **Lighting (`0x07`):**
   - Send 1× `0x07` packet (`ms = epoch_ms as u16` BE, or `0x0000` for `Custom`).
   - Sleep **30 ms**.
3. **Keymap (`0x18`) + Active Macros (`0x19`):**
   - Scan `LAYER = 0` (`pos = 0..132`), then `LAYER = 2` (`pos = 0..132`).
   - For each macro-bound key encountered: assign next `slot` (`0..=9`), send its 5× `0x19` packets **immediately** (each draining input buffer + waiting up to 100 ms for ACK `r[1] == 0x19`, max 4 sends), and put `[0x10, key_dec, slot, 0x00]` in the keymap buffer.
   - Every 14 entries (`LEN = 0x38`) and at `pos = 131` (`LEN = 0x18`): send `0x18` packet (no ACK), sleep **10 ms**.
4. **Unused Macro Slot Cleanup (`0x19`):**
   - Sleep **400 ms** after the last `0x18` packet.
   - For each `s` in `used_slots..10`: send 5× zero-payload `0x19` packets (`LEN = 0x3A × 4`, `0x18`), each waiting for ACK `r[1] == 0x19` (100 ms timeout, max 4 sends).

**Critical Safety Invariants:**
1. **Never send unverified opcodes** (especially raw WitMod app commands like `0x17`, or magnetic `HE` opcodes `0x21..=0x26`, or `0x47`/`0x0F`/`0x46`/`0x14`) — hangs MCU until USB replug.
2. **Never send all-zero `0x18` tables** — `[0x00, 0x00, 0x00, 0x00]` disables keys; every physical key without an explicit remap MUST carry its default unbound entry (`[0x00, Dec, 0x00, 0x00]` or `[0x01, 0x00, 0x00, 0x00]` for Fn). Obtaining the exact 69-key ABNT2 `pos = row * 22 + col` map and default `Dec` values is a hard prerequisite before writing `0x18`.
3. **Always drain input reports (`read_report(0)` loop) before queries/ACKs** (`0x0D`, `0x0A`, `0x19`) so stale reports cannot falsely match `r[1]`.
4. **Close the HID handle immediately on any I/O error** (per Hailstorm baseline in map #1).

---

## 5. Open Questions / Hardware Verification Checklist for Ticket #6

Because `dragonize` never ran its Jieli implementation on real hardware, the following specific items should be safely verified on the Husky Hailstorm (`0x4A4C:0xE987`) using only the verified opcodes (`0x07`, `0x09`, `0x18`, `0x19`) once the 69-key ABNT2 matrix map is confirmed:

1. **`0x07` undocumented fields:** Does `dir` (`p[12]`, e.g., `0`/`1`) change animation direction on `Wave (2)`, `Radar (4)`, `Aurora (7)`, `Striation (15)`? Does `on = 0` (`p[14]`) turn LEDs off vs `bright = 0`? Does `Neon (3)` honor `R/G/B` when `colourful = 0`?
2. **`0x09` multi-slot behavior:** Does writing `SLOT = 1..=4` store separate onboard custom RGB layouts, or is only `SLOT = 0` active?
3. **`0x18` `LAYER = 2` (FN layer) behavior:** When `LAYER = 2` is populated with each key's own default `Dec` (as `dragonize` and WitMod do for unbound FN entries), do Hailstorm's factory firmware FN combos (e.g., `Fn+1..=0` → `F1..F10`, `Fn+Arrows` → brightness/speed) remain intact, or does writing `LAYER = 2` override them?
4. **`Magic Fn` / `[0x14, 0x00, 0x00, 0x00]`:** Does Hailstorm's official Windows software expose a "Magic Fn" setting, or is CapsLock-as-Fn simply remapping CapsLock to `[0x01, 0x00, 0x00, 0x00]`?
5. **`0x19` ACK payload & BCD delay:** Confirm `0x19` ACK returns `r[1] == 0x19` (and check whether `r[2]`/`r[4]` echo `slot`/`N`), confirm `jl_delay` hybrid binary (`< 256`) / BCD (`>= 256`) timing on real keystrokes, and confirm whether unused-slot clearing (`Sleep(400)` + 50 packets) is strictly needed or only needed when shrinking used macro count.
6. **ABNT2 key `Dec` usages:** Confirm exact HID Usage IDs used by Hailstorm firmware for ABNT2-specific keys (`Ç` = `0x33`, `~`/`^` = `0x34`, `´`/`\`` = `0x2F`, `[`/`{` = `0x30`, `]`/`}` = `0x31` or `0x32`, `\`/`|` = `0x64`, `/` `?` = `0x87`).
