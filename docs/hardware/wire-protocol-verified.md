# Husky Hailstorm 65% ABNT2 — Verified Wire Protocol Findings

- **Ticket:** [Verify key remapping (0x18), macros (0x19), and conditional lighting fields on physical hardware](https://github.com/DaniDMoura/openhailstorm/issues/9) (part of [Native Linux Rust Configurator for Husky Hailstorm 65% ABNT2](https://github.com/DaniDMoura/openhailstorm/issues/1))
- **Hardware:** Husky Hailstorm 65% ABNT2 (`0x4A4C:0xE987`), firmware `WM32W5152,01,KB,EZ,MK69_JLRGB,1.04`
- **Matrix Reference:** [docs/hardware/abnt2-69-key-matrix.md](./abnt2-69-key-matrix.md)
- **Verification Method:** Throwaway Rust probe (`hidapi` `2.6.7`, `linux-native` `hidraw` backend, strict opcode allowlist `0x0D`/`0x0A`/`0x07`/`0x18`/`0x19`), paired with passive raw HID report capture on `iface=0` (boot keyboard) and `iface=1` (mouse/consumer) for objective usage-code and millisecond-timestamp verification.

---

## 0. Read-Only Handshake Queries (`0x0D` & `0x0A`)

Both handshake queries are strictly read-only (zero onboard state mutation) and safe to run during connection probing and gated smoke tests:

- **`0x0D` Firmware info query:**
  - Request: `[0x01, 0x0D, 0x00...]`
  - Reply: `[0x01, 0x0D, ..., <null-terminated ASCII CSV starting at byte 6>]` — on live hardware returns `WM32W5152,01,KB,EZ,MK69_JLRGB,1.04`.
- **`0x0A` Supported-effects query:**
  - Request: `[0x01, 0x0A, 0x00...]`
  - Reply payload starting at byte 6: `[2, 1, 3, 9, 4, 0, 14, 15, 6, 7, 11, 12, 16, 8, 0xA5, 0x5A, speed_steps, bright_steps]` (`speed_steps = 4`, `bright_steps = 4`).
  - **14 vs. 15 effects gotcha:** `0x0A` returns only the **14** built-in effects; `Custom (10)` (per-key RGB via `0x09` + `0x07 type = 10`) is **not** listed in the `0x0A` reply. Never assert `effects.contains(&LightingEffect::Custom)` against `0x0A` output.

---

## 1. Conditional `0x07` Lighting Fields

Packet format: `[0x01, 0x07, 0x00, 0x00, 0x00, 0x0E, type, bright, speed, R, G, B, dir, 0x00, on, 0x00, colourful, 0x00..., ms_hi, ms_lo]`.

| Field | Byte | Verified Hardware Behavior | Spec Decision |
| :--- | :---: | :--- | :--- |
| `dir` | `p[12]` | **Ignored.** Tested `Wave (2)` (`dir = 0, 1, 2` all left-to-right), `Radar (4)` (`dir = 0, 1` both clockwise), and `Striation (15)` (`dir = 0, 1` both left-to-right). `Aurora (7)` is actually a symmetric reactive row-spread effect (lighting keys left and right along the pressed key's row). | Always send `0x00`. Do **not** expose a direction control in the UI. |
| `on` | `p[14]` | **Ignored.** Sending `Static (0)` with `bright = 4, RGB = (255,255,255), on = 0` left LEDs bright white. | Always send `0x01`. |
| `bright` | `p[7]` | **`bright = 0` turns LEDs completely OFF.** Steps `0..=4` represent Off + 4 active brightness levels. | Use `bright = 0` for LEDs Off. |
| `Neon (3)` static RGB | `p[9..12], p[16]` | **Honored.** Sending `effect = 3, colourful = 0, RGB = (255, 0, 0)` produced red breathing/pulsing LEDs (did not ignore static color). | Expose color picker + Rainbow toggle (`colourful`) on `Neon (3)` like other animated effects. |

---

## 1.1 `0x09` Per-Key RGB (`Per-Key Map`)

8 write-only packets covering the 6×22 (132-slot) hardware matrix (`SLOT = 0`, no ACK awaited), followed by `0x07` (`type = 10`, `colourful = 0`, `ms = 0x0000`):

- **Packet format:** `[0x01, 0x09, 0x00, 0x00, n, len, R0, G0, B0, ...]`
  - `n = 0..=6`: `len = 54` (`0x36`, 18 slots × 3 RGB bytes; slots `0..126`)
  - `n = 7`: `len = 18` (`0x12`, 6 slots × 3 RGB bytes; slots `126..132`, trailing bytes `0x00`)
- **Unused slots:** All 63 unmapped slots in [abnt2-69-key-matrix.md §5](./abnt2-69-key-matrix.md) stay `[0, 0, 0]`.
- **Pacing:** `2 ms` sleep after each `0x09` packet, then `5 ms` sleep before sending `0x07 (type = 10, ms = 0)`.

---

## 2. `0x18` Key Remapping (`Base Layer` & `FN Layer`)

10 packets per layer (`LAYER = 0x00` Base, `LAYER = 0x02` FN; `9 × 14` entries at `LEN = 0x38` + `1 × 6` entries at `LEN = 0x18`; 10 ms inter-packet sleep):

- **Packet header (6 bytes):** `[0x01, 0x18, LAYER, 0x00, N, LEN, entries..., 0x00...]`
  - `N = 0..=8`: `LEN = 0x38` (56 bytes = 14 × 4-byte entries covering `pos = 14*N .. 14*N + 14`; bytes `62..64` = `0x00`)
  - `N = 9`: `LEN = 0x18` (24 bytes = 6 × 4-byte entries covering `pos = 126..132`; bytes `30..64` = `0x00`)
- **Macro trigger entry:** `[0x10, key_dec, slot, 0x00]` where `slot ∈ 0..=9` (assigned sequentially scanning `LAYER = 0` then `LAYER = 2`) and `key_dec` is the key's factory HID usage (`0xF6` for physical `Fn`).
- **Mouse button masks (`[0x12, 0x00, mask, 0x00]`):** `0x01` Left, `0x02` Right, `0x04` Middle, `0x08` Back, `0x10` Forward. Mouse wheel (`[0x12, 0x01, dir, 0x00]`): `0x01` Wheel Up, `0xFF` Wheel Down.
- **15 verified WitMod Media codes (`[0x07, code, 0x00, 0x00]`):**
  `0x10` Vol+, `0x11` Vol−, `0x12` Mute, `0x13` Play/Pause, `0x14` Next Track, `0x15` Prev Track, `0x16` Stop, `0x17` Media Player, `0x20` Search, `0x23` Browser/Home, `0x30` Calculator, `0x32` My Computer, `0x34` Email, `0x38` Display Brightness+, `0x39` Display Brightness−.

### 2.1 Verified ABNT2 Factory HID Usages (`iface=0` raw capture)

All 7 ABNT2-specific **Physical Keys** confirmed directly on unmodified factory firmware (and updated in [abnt2-69-key-matrix.md](./abnt2-69-key-matrix.md)):

| Keycap | Matrix `(r, c)` / `pos` | Verified HID Usage (`0x07`) |
| :--- | :---: | :---: |
| `´ \`` | `(2, 11)` / `55` | `0x2F` |
| `[ {` | `(2, 12)` / `56` | `0x30` |
| `Ç` | `(3, 11)` / `77` | `0x33` |
| `~ ^` | `(3, 12)` / `78` | `0x34` |
| `] }` | `(3, 13)` / `79` | **`0x32`** *(not `0x31`)* |
| `\ \|` | `(4, 1)` / `89` | `0x64` |
| `/ ?` | `(4, 11)` / `99` | **`0x87`** *(not `0x38`)* |

### 2.2 Verified 4-Byte Entry Categories

All tested categories work on **Base Layer (`LAYER = 0`)**:

| Category | Wire Entry `[b0, b1, b2, b3]` | Verified Raw HID Result |
| :--- | :--- | :--- |
| Disabled | `[0x00, 0x00, 0x00, 0x00]` | Zero HID reports emitted |
| Standard Key | `[0x00, 0x68, 0x00, 0x00]` | `iface=0`: `keys=[0x68]` (`F13`) |
| 1-Mod Combo | `[0x13, 0xE1, 0x69, 0x00]` | `iface=0`: `mods=LShift, keys=[0x69]` (`LShift+F14`) |
| 2-Mod Combo | `[0x13, 0xE0, 0xE1, 0x6A]` | `iface=0`: `mods=LCtrl+LShift, keys=[0x6A]` (`LCtrl+LShift+F15`) |
| `CapsLk` → `Fn` | `[0x01, 0x00, 0x00, 0x00]` | Activates both hardcoded factory `Fn` shortcuts (`End`, lighting) and custom `LAYER = 2` bindings identically to physical `Fn` |
| WitMod Media Key | `[0x07, 0x13, 0x00, 0x00]` | `iface=1`: `03 CD 00` / `03 00 00` (Consumer `0x00CD` Play/Pause) |
| Mouse Button | `[0x12, 0x00, 0x04, 0x00]` | `iface=1`: `02 04 00 00 00 00 00` (Mouse Middle) |
| Mouse Wheel Up / Down | `[0x12, 0x01, 0x01/0xFF, 0x00]` | `iface=1`: `02 00 00 00 00 00 01` / `... FF` |

### 2.3 Critical `FN Layer` (`LAYER = 2`) Precedence Behavior

1. **Unbound `LAYER = 2` entries preserve factory `Fn`:** Writing `LAYER = 2` with every **Physical Key** set to its own factory `Dec` (as in `dragonize`/WitMod) **100% preserves Hailstorm's factory `Fn` shortcuts** (`Fn+1` → `F1`, `Fn+Esc` → `' "`, `Fn+A` → `Play/Pause`, `Fn+↓/↑` → brightness).
2. **Hardcoded factory `Fn` keys take firmware precedence over `LAYER = 2`:** Attempting to override a key that already has a built-in factory `Fn` action on `LAYER = 2` (tested on `1` → `F17`, `Del` → `F16`, `Home` → `Play/Pause`, `PgDn` → `Wheel Up`, and `PgUp` → `F17`) **does not override the firmware action** (`Fn+1` still emits `F1`, `Fn+PgDn` still emits `End`, `Fn+Del`/`Fn+Home` still control lighting).
3. **Non-factory-Fn keys freely accept `LAYER = 2` bindings:** Keys without a built-in factory `Fn` action execute custom `LAYER = 2` bindings for standard keys (`Fn+L` / `CapsLk+L` → `F16`), Media keys (`Fn+W` → `Play/Pause`), and Mouse actions (`Fn+L` → `Wheel Up`).
4. **UI / Domain Spec implication:** The configurator's **FN Layer** editor should visually distinguish **firmware-reserved factory `Fn` keys** (read-only / locked with their factory sub-legend) from **user-programmable `FN Layer` keys** so users are never misled into binding an `FN Layer` key the firmware will ignore.

### 2.4 Queued `0x18` Input Reports

Sending 20× `0x18` packets (both layers) queues **20 unread input reports** on the control HID interface (`drained=20` observed immediately before the next `0x19` write). Draining input reports (`read_timeout(0)` loop) before every `0x19`, `0x0D`, or `0x0A` exchange is **mandatory**.

---

## 3. `0x19` Macros & ACK Behavior

5 packets per slot (`SLOT = 0..=9`, 256-byte block: 8-byte header + up to 62 × 4-byte events):

- **Packet header (6 bytes):** `[0x01, 0x19, SLOT, 0x00, N, LEN, payload..., 0x00...]`
  - `N = 0..=3`: `LEN = 0x3A` (58 bytes; block offsets `0..58`, `58..116`, `116..174`, `174..232`)
  - `N = 4`: `LEN = 0x18` (24 bytes; block offsets `232..256`; trailing bytes `30..64` = `0x00`)
- **8-byte block header (`block[0..8]`):** `[0x00, mode_0_based, 0x00, (events.len() * 4) as u8, 0x00, repeat, 0x00, 0x00]`
  - `mode_0_based`: `0x00` Play Once (`repeat = 1`), `0x01` Repeat N× (`repeat = 2..=255`), `0x02` Toggle (`repeat = 1`), `0x03` While Held (`repeat = 1`).
- **4-byte event record (`block[8 + 4*i .. 12 + 4*i]`):** `[code, (is_down << 4) | is_mouse, wait_hi, wait_lo]`
  - Keyboard (`is_mouse = 0`): `0x10` Down / `0x00` Up, `code` = USB HID Page `0x07` usage.
  - Mouse (`is_mouse = 1`): `0x11` Down / `0x01` Up, `code` ∈ `{0x01 Left, 0x02 Right, 0x04 Middle}`.

### 3.1 Critical Correction vs. `dragonize`: Plain 16-Bit Big-Endian Binary Delays (NOT Packed BCD)

Live millisecond-timestamped capture on `MK69_JLRGB, 1.04` disproved `dragonize`'s hybrid binary/BCD delay encoding:

| Encoded Bytes `[wait_hi, wait_lo]` | Intended (if BCD) | Big-Endian Binary Value | Measured Hardware Delay |
| :---: | :---: | :---: | :---: |
| `[0x00, 0x64]` | 100 ms | `100 ms` | **`99 ms`** |
| `[0x00, 0xFA]` | 250 ms | `250 ms` | **`252 ms`** |
| `[0x03, 0x00]` | 300 ms *(BCD)* | `768 ms` | **`767 ms`** |
| `[0x06, 0x50]` | 650 ms *(BCD)* | `1616 ms` | **`1616 ms`** |
| `[0x01, 0x2C]` | *(plain BE)* | `300 ms` | **`300 ms`** |
| `[0x03, 0xE8]` | *(plain BE)* | `1000 ms` | **`1000 ms`** |

**Verified rule:** Encode every post-event delay `[wait_hi, wait_lo]` as **plain `u16` big-endian milliseconds (`ms.to_be_bytes()`)** across the full range (`0..=9999 ms`; never pack BCD).

### 3.2 ACK Payload, Playback Modes, Mouse Events & Slot Clearing

- **ACK Payload:** Every `0x19` packet (active uploads and zero-clears) ACKed on attempt 1 with `64` bytes: `01 19 00 00 00 00 ...`. Bytes `r[2]` and `r[4]` are always `0x00` (they do **not** echo `slot` or `N`). Match strictly `r.len() > 1 && r[1] == 0x19` after draining queued input reports.
- **All 4 Playback Modes verified:**
  - Mode 1 (`b[1] = 0x00`, `repeat = 1`): **Play Once** ✅
  - Mode 2 (`b[1] = 0x01`, `repeat = 3`): **Repeat N Times** (emitted exactly 3 cycles) ✅
  - Mode 3 (`b[1] = 0x02`, `repeat = 1`): **Toggle** (looped until second tap stopped it cleanly) ✅
  - Mode 4 (`b[1] = 0x03`, `repeat = 1`): **While Held** (looped while held, stopped immediately on release) ✅
  - On completion/stop, firmware automatically emits clean all-zero release reports across keyboard, consumer, and mouse interfaces.
- **Mouse Events inside Macros (`type = 0x11` Down / `0x01` Up):** Confirmed **Middle (`0x04`)**, **Left (`0x01`)**, and **Right (`0x02`)** via raw `iface=1` Report ID `0x02` (`02 04 ...`, `02 01 ...`, `02 02 ...`) ✅.
- **Unused-slot clearing & `Sleep(400)`:**
  - Leaving unused slots populated while removing their `[0x10, dec, slot, 0]` keymap reference in `0x18` did not mis-trigger reverted keys.
  - Zero-clearing all 10 slots immediately after `0x18` **without** `Sleep(400)` succeeded on attempt 1 for all 50 packets once the 20 queued `0x18` reports were drained. Keeping zero-clear of unused slots `used_slots..10` on **Apply** is fast and keeps onboard memory deterministic.

---

## 4. Linux udev Rule Refinement

Confirmed `/etc/udev/rules.d/69-openhailstorm.rules` (sorted before `73-seat-late.rules`) grants clean seat-ACL non-root access without world-writable `MODE="0666"`:

```udev
SUBSYSTEM=="hidraw", ATTRS{idVendor}=="4a4c", ATTRS{idProduct}=="e987", MODE="0660", TAG+="uaccess"
```

---

## 5. Verified Packet Framing & Header Reference

All control-interface (`iface=2`, `0xFF1B:0x0091`) reports are 64 bytes with common 6-byte header `[0x01, WIRE_CMD, ARG0, ARG1, PKT_INDEX, PAYLOAD_LEN]`, zero-padded to 64 bytes.

| Opcode | Name | Count | Header `[0..6]` | Payload / Timing / ACK |
| :---: | :--- | :---: | :--- | :--- |
| `0x0D` | Firmware Query | 1 | `[0x01, 0x0D, 0x00, 0x00, 0x00, 0x00]` | Drain input before write; reply `r[1] == 0x0D`, CSV string at `r[6..]` |
| `0x0A` | Effects Query | 1 | `[0x01, 0x0A, 0x00, 0x00, 0x00, 0x00]` | Drain input before write; reply `r[1] == 0x0A`, effect IDs + `0xA5`/`0x5A` sentinel + `speed_steps`, `bright_steps` |
| `0x07` | Global Lighting | 1 | `[0x01, 0x07, 0x00, 0x00, 0x00, 0x0E]` | `[type, bright, speed, R, G, B, 0x00, 0x00, 0x01, 0x00, colourful, 0x00..., ms_hi, ms_lo]` (`ms = 0x0000` for `Custom (10)`); `30 ms` sleep after write |
| `0x09` | Per-Key RGB | 8 | `[0x01, 0x09, 0x00, 0x00, N, LEN]` | `SLOT = 0x00`; `N = 0..=6` `LEN = 0x36` (54 B = 18 RGB), `N = 7` `LEN = 0x12` (18 B = 6 RGB); `2 ms` sleep each, `5 ms`, then `0x07` (`type = 10, ms = 0`) |
| `0x18` | Layer Key Bindings | 10 / layer | `[0x01, 0x18, LAYER, 0x00, N, LEN]` | `LAYER = 0x00` (Base) / `0x02` (FN); `N = 0..=8` `LEN = 0x38` (56 B = 14×4 B), `N = 9` `LEN = 0x18` (24 B = 6×4 B); `10 ms` sleep each; **mandatory input drain after** |
| `0x19` | Macros & Slot Clears | 5 / slot | `[0x01, 0x19, SLOT, 0x00, N, LEN]` | `SLOT = 0..=9`; `N = 0..=3` `LEN = 0x3A` (58 B), `N = 4` `LEN = 0x18` (24 B); drain + 4-retry `100 ms` ACK `r.len() > 1 && r[1] == 0x19` |

**`0x19` 256-byte macro block layout** (split across the 5 packets above; all-zero payload clears a **Macro Slot**):
- **8-byte header (`b[0..8]`):** `[0x00, mode_0_based, 0x00, event_bytes, 0x00, repeat, 0x00, 0x00]`
- **Up to 62× 4-byte events (`b[8..256]`):** `[code, (is_down << 4) | is_mouse, wait_hi, wait_lo]` (delay encoded as plain `u16` big-endian milliseconds, `0..=9999 ms`)
