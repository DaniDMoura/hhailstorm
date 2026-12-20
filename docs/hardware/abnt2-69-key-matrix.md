# Husky Hailstorm 65% ABNT2 — Verified 69-Key Matrix Map

- **Ticket:** [Verify the 69-key ABNT2 matrix slot mapping on the physical keyboard](https://github.com/DaniDMoura/hhailstorm/issues/5) (part of [Native Linux Rust Configurator for Husky Hailstorm 65% ABNT2](https://github.com/DaniDMoura/hhailstorm/issues/1))
- **Hardware:** Husky Hailstorm 65% ABNT2 (`0x4A4C:0xE987`), USB Product String `"Teclado Gamer Husky Hailstrom"` *(sic)*
- **Control Interface:** USB Interface `2`, Usage Page `0xFF1B`, Usage `0x0091`, `/dev/hidraw*`
- **Firmware (`0x0D`):** `WM32W5152,01,KB,EZ,MK69_JLRGB,1.04`
- **Physical Layout Reference:** [assets/husky-hailstorm.png](../../assets/husky-hailstorm.png)
- **Matrix Dimensions:** `6` rows (`0..=5`) × `22` columns (`0..=21`) = `132` slots (`pos = row * 22 + col`)
  - **Mapped Physical Keys:** `69`
  - **Unused Slots:** `63` (verified 100% dark when lit Red)

---

## 1. Host Transport & udev Verification

Verified non-root access on Linux using `hidapi` `2.6.7` (`default-features = false, features = ["linux-native"]`, `hidraw` backend) with strictly verified opcodes (`0x0D`, `0x09`, and `0x07` with `type = 10, ms = 0`), non-blocking input draining (`read_timeout(0)`), positive-timeout reads (`<= 300 ms`), and immediate handle drop on error/exit.

- **udev rule verified (`/etc/udev/rules.d/99-husky-hailstorm.rules`):**
  ```udev
  SUBSYSTEM=="hidraw", ATTRS{idVendor}=="4a4c", ATTRS{idProduct}=="e987", MODE="0666", TAG+="uaccess"
  KERNEL=="hidraw*", ATTRS{idVendor}=="4a4c", ATTRS{idProduct}=="e987", MODE="0666", TAG+="uaccess"
  ```
- **Enumerated interfaces for `4a4c:e987`:**
  - `iface=0` (`usage_page=0x0001, usage=0x0006`): standard keyboard HID
  - `iface=1` (`usage_page=0x0001/0x000c`): mouse / consumer / system / extra keyboard collections
  - `iface=2` (`usage_page=0xFF1B, usage=0x0091`): vendor control interface (opened non-root as `/dev/hidraw6`)
- **`0x0D` query reply:** `WM32W5152,01,KB,EZ,MK69_JLRGB,1.04`

---

## 2. Verification Method

1. **Row Sweep (`0x09` + `0x07 type=10, ms=0`):** Painted all 6 matrix rows simultaneously (`row 0=Red, 1=Green, 2=Blue, 3=Yellow, 4=Cyan, 5=Magenta`). Confirmed `row 0` is completely unused, physical rows 1–5 map to matrix rows `1..=5`, and **ISO Enter** sits on **matrix row `3`** (not row `2`).
2. **Column Group Sweeps:** Painted 4 columns at a time across all 6 rows (`Red, Green, Blue, White`) across `cols 0..3`, `4..7`, `8..11`, `12..15`, and `16..19`, photographing each frame to locate every key and every interior gap (`(3,1)`, `(1,13)`, `(1,15)`, `(2,13..15)`, `(3,15)`, `(4,12)`, `(4,14)`, `(5,3..5)`, `(5,7..8)`, `(5,10)`, `(5,13)`).
3. **Bijective Complement Check:**
   - **Unmapped Check:** Lit all `63` unmapped slots bright Red (`(255, 0, 0)`) and all `69` mapped slots OFF → entire **Keyboard** confirmed **100% dark** (zero hidden LEDs in `row 0`, `cols 17..21`, or any interior gap).
   - **Mapped Check:** Lit all `69` mapped slots bright White (`(255, 255, 255)`) and all `63` unmapped slots OFF → all **69 Physical Keys** confirmed lit.
4. **Restore:** Restored `Wave` lighting via `0x07` (`type=2, bright=3, speed=2, colourful=1`).

---

## 3. Complete 69-Key ABNT2 Matrix Table

Physical legends and widths (`u`) match the stock ABNT2 layout in [assets/husky-hailstorm.png](../../assets/husky-hailstorm.png). `Expected HID Usage` lists standard USB HID Keyboard/Keypad Page (`0x07`) usages as a starting baseline for `0x18` key-remapping verification in [Verify key remapping (0x18), macros (0x19), and conditional lighting fields on physical hardware](https://github.com/DaniDMoura/hhailstorm/issues/9); ABNT2-specific usages marked *(verify in #9)* must be confirmed on live hardware before locking default `0x18` tables.

### Physical Row 1 — Matrix Row `1` (`15` keys, `16.0u`)

| # | Row | Col | `pos` (`r*22+c`) | Stock Keycap | Sub-legend / Fn | Width (`u`) | Expected HID Usage (`0x07`) |
| ---: | ---: | ---: | ---: | :--- | :--- | ---: | :--- |
| 1 | 1 | 0 | 22 | `Esc` | `' "` | 1.00 | `0x29` |
| 2 | 1 | 1 | 23 | `1 !` | `F1` `¹` | 1.00 | `0x1E` |
| 3 | 1 | 2 | 24 | `2 @` | `F2` `²` | 1.00 | `0x1F` |
| 4 | 1 | 3 | 25 | `3 #` | `F3` `³` | 1.00 | `0x20` |
| 5 | 1 | 4 | 26 | `4 $` | `F4` `£` | 1.00 | `0x21` |
| 6 | 1 | 5 | 27 | `5 %` | `F5` `¢` | 1.00 | `0x22` |
| 7 | 1 | 6 | 28 | `6 ¨` | `F6` `¬` | 1.00 | `0x23` |
| 8 | 1 | 7 | 29 | `7 &` | `F7` | 1.00 | `0x24` |
| 9 | 1 | 8 | 30 | `8 *` | `F8` | 1.00 | `0x25` |
| 10 | 1 | 9 | 31 | `9 (` | `F9` | 1.00 | `0x26` |
| 11 | 1 | 10 | 32 | `0 )` | `F10` | 1.00 | `0x27` |
| 12 | 1 | 11 | 33 | `- _` | `F11` | 1.00 | `0x2D` |
| 13 | 1 | 12 | 34 | `= +` | `F12` `§` | 1.00 | `0x2E` |
| 14 | 1 | 14 | 36 | `Backspace` (`←`) | — | 2.00 | `0x2A` |
| 15 | 1 | 16 | 38 | `Del` | Lighting icon | 1.00 | `0x4C` |

### Physical Row 2 — Matrix Row `2` (`14` keys + top of ISO Enter from Row 3, `16.0u`)

| # | Row | Col | `pos` (`r*22+c`) | Stock Keycap | Sub-legend / Fn | Width (`u`) | Expected HID Usage (`0x07`) |
| ---: | ---: | ---: | ---: | :--- | :--- | ---: | :--- |
| 16 | 2 | 0 | 44 | `Tab` | — | 1.50 | `0x2B` |
| 17 | 2 | 1 | 45 | `Q` | Backlight/record icon | 1.00 | `0x14` |
| 18 | 2 | 2 | 46 | `W` | — | 1.00 | `0x1A` |
| 19 | 2 | 3 | 47 | `E` | `€` | 1.00 | `0x08` |
| 20 | 2 | 4 | 48 | `R` | — | 1.00 | `0x15` |
| 21 | 2 | 5 | 49 | `T` | — | 1.00 | `0x17` |
| 22 | 2 | 6 | 50 | `Y` | — | 1.00 | `0x1C` |
| 23 | 2 | 7 | 51 | `U` | — | 1.00 | `0x18` |
| 24 | 2 | 8 | 52 | `I` | — | 1.00 | `0x0C` |
| 25 | 2 | 9 | 53 | `O` | — | 1.00 | `0x12` |
| 26 | 2 | 10 | 54 | `P` | `prt sc` | 1.00 | `0x13` |
| 27 | 2 | 11 | 55 | `´ \`` | `scr lk` | 1.00 | `0x2F` *(verify in #9)* |
| 28 | 2 | 12 | 56 | `[ {` | `ª` | 1.00 | `0x30` *(verify in #9)* |
| 29 | 2 | 16 | 60 | `Home` | Lighting icon | 1.00 | `0x4A` |

### Physical Row 3 — Matrix Row `3` (`15` keys incl. ISO Enter, `16.0u`)

| # | Row | Col | `pos` (`r*22+c`) | Stock Keycap | Sub-legend / Fn | Width (`u`) | Expected HID Usage (`0x07`) |
| ---: | ---: | ---: | ---: | :--- | :--- | ---: | :--- |
| 30 | 3 | 0 | 66 | `CapsLk` | `magic fn` | 1.75 | `0x39` |
| 31 | 3 | 2 | 68 | `A` | `⏯` | 1.00 | `0x04` |
| 32 | 3 | 3 | 69 | `S` | `⏮` | 1.00 | `0x16` |
| 33 | 3 | 4 | 70 | `D` | `⏭` | 1.00 | `0x07` |
| 34 | 3 | 5 | 71 | `F` | `🔇` | 1.00 | `0x09` |
| 35 | 3 | 6 | 72 | `G` | `🔉` | 1.00 | `0x0A` |
| 36 | 3 | 7 | 73 | `H` | `🔊` | 1.00 | `0x0B` |
| 37 | 3 | 8 | 74 | `J` | `ins` | 1.00 | `0x0D` |
| 38 | 3 | 9 | 75 | `K` | `pause` | 1.00 | `0x0E` |
| 39 | 3 | 10 | 76 | `L` | — | 1.00 | `0x0F` |
| 40 | 3 | 11 | 77 | `Ç` | `;` | 1.00 | `0x33` *(verify in #9)* |
| 41 | 3 | 12 | 78 | `~ ^` | `:` | 1.00 | `0x34` *(verify in #9)* |
| 42 | 3 | 13 | 79 | `] }` | `º` | 1.00 | `0x32` / `0x31` *(verify in #9)* |
| 43 | 3 | 14 | 80 | `Enter` (ISO) | `↵` | 1.25 / 1.50 (L) | `0x28` |
| 44 | 3 | 16 | 82 | `PgUp` | — | 1.00 | `0x4B` |

### Physical Row 4 — Matrix Row `4` (`15` keys, `16.0u`)

| # | Row | Col | `pos` (`r*22+c`) | Stock Keycap | Sub-legend / Fn | Width (`u`) | Expected HID Usage (`0x07`) |
| ---: | ---: | ---: | ---: | :--- | :--- | ---: | :--- |
| 45 | 4 | 0 | 88 | `LShift` | — | 1.25 | `0xE1` |
| 46 | 4 | 1 | 89 | `\ \|` | — | 1.00 | `0x64` *(verify in #9)* |
| 47 | 4 | 2 | 90 | `Z` | — | 1.00 | `0x1D` |
| 48 | 4 | 3 | 91 | `X` | — | 1.00 | `0x1B` |
| 49 | 4 | 4 | 92 | `C` | — | 1.00 | `0x06` |
| 50 | 4 | 5 | 93 | `V` | — | 1.00 | `0x19` |
| 51 | 4 | 6 | 94 | `B` | — | 1.00 | `0x05` |
| 52 | 4 | 7 | 95 | `N` | — | 1.00 | `0x11` |
| 53 | 4 | 8 | 96 | `M` | — | 1.00 | `0x10` |
| 54 | 4 | 9 | 97 | `, <` | — | 1.00 | `0x36` |
| 55 | 4 | 10 | 98 | `. >` | — | 1.00 | `0x37` |
| 56 | 4 | 11 | 99 | `/ ?` | `°` | 1.00 | `0x87` / `0x38` *(verify in #9)* |
| 57 | 4 | 13 | 101 | `RShift` | — | 1.75 | `0xE5` |
| 58 | 4 | 15 | 103 | `↑` | Brightness + | 1.00 | `0x52` |
| 59 | 4 | 16 | 104 | `PgDn` | `end` | 1.00 | `0x4E` |

### Physical Row 5 — Matrix Row `5` (`10` keys, `16.0u`)

| # | Row | Col | `pos` (`r*22+c`) | Stock Keycap | Sub-legend / Fn | Width (`u`) | Expected HID Usage (`0x07`) |
| ---: | ---: | ---: | ---: | :--- | :--- | ---: | :--- |
| 60 | 5 | 0 | 110 | `LCtrl` | — | 1.25 | `0xE0` |
| 61 | 5 | 1 | 111 | `Win` | Win Lock | 1.25 | `0xE3` |
| 62 | 5 | 2 | 112 | `LAlt` | — | 1.25 | `0xE2` |
| 63 | 5 | 6 | 116 | `Space` | — | 6.25 | `0x2C` |
| 64 | 5 | 9 | 119 | `RAlt` | — | 1.00 | `0xE6` |
| 65 | 5 | 11 | 121 | `Fn` | — | 1.00 | *Fn* (`[0x01, 0, 0, 0]`) |
| 66 | 5 | 12 | 122 | `RCtrl` | — | 1.00 | `0xE4` |
| 67 | 5 | 14 | 124 | `←` | Lighting speed − | 1.00 | `0x50` |
| 68 | 5 | 15 | 125 | `↓` | Brightness − | 1.00 | `0x51` |
| 69 | 5 | 16 | 126 | `→` | Lighting speed + | 1.00 | `0x4F` |

---

## 4. Visual 6×22 Matrix Grid

Columns `17..=21` are unused on every row; Row `0` is unused on every column.

```text
Col:   0      1      2      3      4      5      6      7      8      9      10     11     12     13     14     15     16     17..21
Row 0: .      .      .      .      .      .      .      .      .      .      .      .      .      .      .      .      .      .....
Row 1: Esc    1      2      3      4      5      6      7      8      9      0      -      =      .      Bksp   .      Del    .....
Row 2: Tab    Q      W      E      R      T      Y      U      I      O      P      ´      [      .      .      .      Home   .....
Row 3: Caps   .      A      S      D      F      G      H      J      K      L      Ç      ~      ]      Enter  .      PgUp   .....
Row 4: LShft  \      Z      X      C      V      B      N      M      ,      .      /      .      RShft  .      Up     PgDn   .....
Row 5: LCtrl  Win    LAlt   .      .      .      Space  .      .      RAlt   .      Fn     RCtrl  .      Left   Down   Right  .....
```

---

## 5. Complete Unused Slot Inventory (`63` slots)

All `63` unused slots below must remain `[0, 0, 0]` in `0x09` packets (optional; controls no LED) and `[0x00, 0x00, 0x00, 0x00]` in `0x18` **Base Layer** and **FN Layer** packets:

| Matrix Row | Unused Columns | Unused `pos` Indices | Count |
| :---: | :--- | :--- | ---: |
| `0` | `0..=21` | `0..=21` | 22 |
| `1` | `13`, `15`, `17..=21` | `35`, `37`, `39..=43` | 7 |
| `2` | `13..=15`, `17..=21` | `57..=59`, `61..=65` | 8 |
| `3` | `1`, `15`, `17..=21` | `67`, `81`, `83..=87` | 7 |
| `4` | `12`, `14`, `17..=21` | `100`, `102`, `105..=109` | 7 |
| `5` | `3..=5`, `7..=8`, `10`, `13`, `17..=21` | `113..=115`, `117..=118`, `120`, `123`, `127..=131` | 12 |
| **Total** | | | **63** |

---

## 6. Notable Non-Obvious Hardware Findings

1. **Row `0` is empty:** All 69 **Physical Keys** reside in matrix rows `1..=5` (`pos 22..=126`); `row 0` (`pos 0..=21`) is reserved for an F-key row absent on this 65% layout.
2. **Home-row gap at `(3, 1)` (`pos = 67`):** `CapsLk` is at `(3, 0)`, `(3, 1)` is unused, and `A` starts at `(3, 2)` (`pos = 68`). This aligns `A..L` vertically with `Z..M` and `2..0` rather than `Q..P`, shifting the entire home row by +1 column relative to naive indexing.
3. **ISO Enter lives on Row `3`:** Despite spanning physical rows 2 and 3, ISO `Enter` is wired to `(3, 14)` (`pos = 80`), leaving `(2, 13..=15)` unused.
4. **Rightmost nav column + `→` align on Col `16`:** `Del` `(1, 16)`, `Home` `(2, 16)`, `PgUp` `(3, 16)`, `PgDn` `(4, 16)`, and `→` `(5, 16)` all sit in column `16`, with `cols 17..=21` completely unused on all rows.
5. **Bottom-row and right-cluster gaps:** `Space` is at `(5, 6)`, `RAlt` at `(5, 9)`, `Fn` at `(5, 11)` (skipping `(5, 10)`), `RCtrl` at `(5, 12)`, `←` at `(5, 14)` (skipping `(5, 13)`), `↓` at `(5, 15)`, `RShift` at `(4, 13)` (skipping `(4, 12)`), and `↑` at `(4, 15)` (skipping `(4, 14)`).
