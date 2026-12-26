# Husky Hailstorm Configurator — Screen-by-Screen UI & Interaction Specification

- **Ticket:** [Define the screen-by-screen Stitch-to-hardware UI and interaction spec](https://github.com/DaniDMoura/hhailstorm/issues/13) (part of [Native Linux Rust Configurator for Husky Hailstorm 65% ABNT2](https://github.com/DaniDMoura/hhailstorm/issues/1))
- **Visual Baseline:** Exported Google Stitch screens ([docs/design/README.md](./README.md), [`screens/`](./screens/), [`screenshots/`](./screenshots/))
- **Hardware & Protocol Baseline:** [abnt2-69-key-matrix.md](../hardware/abnt2-69-key-matrix.md), [wire-protocol-verified.md](../hardware/wire-protocol-verified.md)
- **Domain & Architecture Baseline:** [GLOSSARY.md](../../GLOSSARY.md), [ADR-0001](../adr/0001-host-owned-profiles-and-full-apply.md), [ADR-0002](../adr/0002-iced-native-gui-toolkit.md), [ADR-0003](../adr/0003-xdg-multi-file-json-storage-and-profile-bundles.md), [ADR-0004](../adr/0004-linux-packaging-and-udev-distribution.md)
- **Validated Stage Prototype:** **Variant A (Studio Underglow + Compact Pill)** on [`prototype/keyboard-stage`](https://github.com/DaniDMoura/hhailstorm/tree/prototype/keyboard-stage) (`492480a`)

---

## 1. Visual System & Theme (`hailstorm-antigravity` Dark-Only)

v1 ships **strictly dark-only** (no light theme toggle; `DESIGN.md`'s light *Hailstorm Monochrome* palette is deferred to post-v1). Relative to the Stitch HTML exports (`#131315` / `#08080A` / `#141417`), surface tokens are intentionally darkened into a deeper obsidian ramp with a **borderless 3-level tonal surface system** so the illuminated white **Keyboard** remains the focal point.

### 1.1 Color Tokens & 3-Level Tonal Ladder

No two touching surfaces share a color hex across any screen, sidebar, or modal:

- **Level 0 (Obsidian panel):** `ag-stage` (`#050507`) wraps both the **Keyboard** stage and the floating right Inspector.
- **Level 1 (Floating Inspector, top header pills, telemetry cards, confirmation modals):** `ag-card` (`#131316`).
- **Level 2 (Direct cards, effect tiles, segmented buttons, footer `Discard`/`Save`, and controls inside Level-1 Inspector or modal):** `ag-input` (`#08080A`) at rest, `ag-elevated` (`#1A1B20`) when selected, `ag-hover` (`#202127`) on hover; disabled buttons use dimmed `#08080A` (`~50%` opacity) with muted text and no hover fill change.
- **Level 3 (Controls nested inside a `#08080A` card — e.g., color picker `Edit` & `HEX` input, `Fill All`, search inputs/dropdown rows, macro rows/delays, Settings wells & `Copy`/`Re-check`):** `ag-card` (`#131316`) for nested wells, text inputs, and unselected rows; `ag-elevated` (`#1A1B20`) for nested action buttons (`#202127` on hover); disabled nested controls use dimmed `#1A1B20` (for action/capture/danger buttons) or dimmed `#131316` (for unselected rows/tiles/segmented buttons) at `~50%` opacity so they stay distinct from their `#08080A` parent card.
- **Sidebar (`#0D0D10`):** `+ New`, `Import`, and the open `···` **Profile** menu card use `ag-card` (`#131316`, `#202127` hover); menu actions inside the open `#131316` menu drop to `ag-input` (`#08080A`, `#202127` hover).

| Token | Hex / RGBA | Usage |
| :--- | :--- | :--- |
| `ag-stage` | `#050507` | Level-0 unified obsidian panel and **Keyboard** stage backdrop |
| `ag-input` | `#08080A` | Level-2 recessed cards, tiles, inputs, inactive buttons; sidebar menu actions |
| `ag-shell` | `#0D0D10` | Window background and left sidebar rail |
| `ag-card` | `#131316` | Level-1 floating Inspector, header pills, telemetry cards, modals; Level-3 nested wells/inputs/unselected rows; sidebar `+ New`/`Import`/menu card |
| `ag-elevated` | `#1A1B20` | Active nav item, selected tiles/segmented options, Level-3 nested action buttons |
| `ag-hover` | `#202127` | Hover fill for interactive rows/buttons, single sidebar divider |
| `ag-border` | `#26272D` | Unfilled slider track only (no panel/button/input resting borders) |
| `ag-border-strong` | `#35363F` | Subtle focus ring on focused text inputs |
| `ag-text` | `#F2F2F4` | Primary text, active icons, filled slider progress |
| `ag-text-muted` | `#8A8C94` | Secondary labels, inactive tabs, muted telemetry |
| `ag-primary` | `#FFFFFF` | Primary CTA fill (`Aplicar no Teclado` / `Apply to Keyboard`), active switch track, active swatch `2px` ring |
| `ag-on-primary` | `#08080A` | Primary CTA foreground, active switch knob |
| `status-synced` | `#34D399` | `Synced` dot & monospace label |
| `status-out-of-sync` | `#FBBF24` | `OutOfSync` / `Unknown` dot, monospace label & warning banners |
| `status-error` | `#F87171` | `Disconnected` / `EACCES` / **Apply** failure / destructive confirmations / invalid input outline |

**Borderless Chrome & Strict Functional Stroke Exceptions:** All chrome outlines are removed from panels, cards, pills, buttons, wells, banners, chips, toggle tracks, scrollbars (transparent rail, `0px` border, subtle hover thumb), confirmation modals (soft dark drop shadow replacing `1px` border), color picker SV/Hue canvases, unselected swatches, Variant A **Key Binding** pills, **FN Layer** lock chips, and the **Macro** mouse capture box. Strokes are retained strictly for three functional indicators:
1. Interactive **Keyboard** stage key hover and selection outlines over keycaps.
2. A `2px` white (`#FFFFFF`) selection ring on the active color swatch (unselected swatches have `0px` border).
3. Text input validation/focus feedback (`1px` red `#F87171` outline when invalid and subtle `#35363F` focus ring when focused; borderless at rest).

*(Internal widget indicators — such as the slider handle's `2px #08080A` cutout and the SV/Hue picker reticle/thumb — are widget geometry rather than chrome borders.)*

### 1.2 Variant A Stage Pill Accents (`2px` Left Category Bar)

All non-default **Key Binding** badges render as borderless lower-half obsidian pills (`rgba(8, 8, 10, 0.88)` fill, `2px` left category bar, monospace short label) leaving stock top ABNT2 keycap legends legible:

| **Key Binding** Category | Accent Hex | Visual Role |
| :--- | :--- | :--- |
| Standard Key | `#F2F2F4` | Crisp white |
| Key Combo (1–2 mods) | `#A78BFA` | Soft violet |
| Media Key | `#38BDF8` | Sky blue |
| Mouse Action | `#2DD4BF` | Teal |
| Macro | `#FBBF24` | Amber |
| Fn | `#34D399` | Emerald |
| Disabled | `#F87171` | Coral red |
| Firmware-Reserved (`FN Layer`) | `#8A8C94` @ `55%` | Dimmed read-only lock chip (`· <sub-legend>`) |

### 1.3 Typography & Geometry

- **Bundled fonts (`include_bytes!`, `OFL-1.1`):** `Inter` (`400`, `500`, `600`) for UI labels/headings and `Spline Sans Mono` (`400`, `500`, `tabular-nums`) for keycodes, hex colors, delays, firmware strings, and telemetry values.
- **Type scale:** `headline-md` `16/22` (600), `title-md` `14/20` (500), `body-md` / `label-lg` `13/18`, `body-sm` / `label-sm` `12/16`, `mono-sm` `12/14`.
- **Corner radii:** `sm: 4px` (swatches/chips), `DEFAULT: 6px` (buttons/inputs), `6–8px` (top header pills, `7px` rounded rectangles), `md: 8px` (nav items/cards), `lg: 12px` (telemetry cards/modals), `xl: 16px` (unified obsidian panel & floating Inspector), `full: 9999px` (toggles/dots).
- **Spacing rhythm:** `4px / 8px` base grid; `14px` outer window shell padding and sidebar gap; `20px` internal padding & column gap inside the unified obsidian panel; `20px` floating Inspector padding.

---

## 2. Localization (`pt-BR` + `en-US` Static Catalog)

v1 ships a zero-crate compile-time string catalog (`enum Locale { PtBr, EnUs }`) with no external i18n runtime dependencies:

- **Default resolution:** If `state.json` has `"locale": "pt-BR"` or `"en-US"`, use it. When omitted or `null`, inspect `LC_ALL` → `LC_MESSAGES` → `LANG` on startup: `pt*` resolves to `Locale::PtBr`, otherwise `Locale::EnUs`.
- **Runtime switching:** Toggleable live in `Configurações` / `Settings`; persists `"locale"` in `state.json` without restarting or losing an active **Draft**.

| Concept | `pt-BR` | `en-US` |
| :--- | :--- | :--- |
| Nav 1–5 | `Iluminação`, `RGB per-key`, `Remapeamento`, `Macros`, `Configurações` | `Lighting`, `Per-Key RGB`, `Key Bindings`, `Macros`, `Settings` |
| Sidebar list header | `Perfis` (`+ Novo`, `Importar`) | `Profiles` (`+ New`, `Import`) |
| Footer actions | `Descartar`, `Salvar`, `Aplicar no Teclado` | `Discard`, `Save`, `Apply to Keyboard` |
| **Sync State** pill (strict precedence) | `Desconectado` > `Sem permissão HID` > `Não verificado` > `Não sincronizado` > `Sincronizado` | `Disconnected` > `HID Permission Needed` > `Unverified` > `Out of Sync` > `Synced` |

---

## 3. Window Geometry, Shared 2-Column Shell & Global Ergonomics

### 3.1 Responsive Layout (`iced 0.14.0`)

All 5 screens share a unified borderless 2-column shell (`Sidebar` + unified `Obsidian Panel` wrapping the fluid **Keyboard** stage and floating right Inspector) so the **Keyboard** and **Sync State** stay anchored everywhere:

- **Default window size:** `1360 × 820` (`app_id: io.github.danidmoura.hhailstorm`)
- **Minimum window size:** `1120 × 680`
- **Outer window padding:** `14px` on `ag-shell` (`#0D0D10`), with a `14px` gap between the sidebar and the obsidian panel.
- **Left Sidebar (`240px` fixed on `#0D0D10`):** Contains:
  1. App title (`Husky Hailstorm`) + semantic version (`vX.Y.Z`).
  2. 5 section navigation buttons.
  3. Single subtle `1px` `#202127` divider between navigation and **Profiles**.
  4. **`Perfis` / `Profiles` section** (replacing Stitch's `Memória Interna` / `Slot 01`): header with borderless `#131316` `+ Novo` and `Importar` buttons, borderless dark-scrollable list of unlimited host-owned **Profiles** showing active selection, subtle dirty dot when **Draft** has unsaved edits, subtle green dot on whichever **Profile** is currently `Synced` in this session, and a `···` / right-click menu card (`#131316` outer surface, `#08080A` actions inside: `Renomear`, `Duplicar`, `Exportar`, `Mover acima/abaixo`, `Excluir` — disabled when only 1 **Profile** remains).
- **Unified Obsidian Panel (`ag-stage` `#050507`, `rounded-xl` `16px`, `0px` border, `20px` internal padding and column gap):** Wraps two children side by side across all 5 screens:
  - **Left fluid Keyboard Stage** containing vertically:
    1. **Top status bar:** Left borderless rounded-rectangle (`7px` radius) **Sync State** pill with `Spline Sans Mono` label tinted to match its status dot (5-state precedence; clicking when `EACCES` jumps to udev section); right borderless rounded-rectangle (`7px` radius) hardware pill showing muted `65% ABNT2` · `69 teclas`/`keys` separated by subtle dots, the active **Profile** name in primary ink (`#F2F2F4`), and a `STATUS_WARN` (`#FBBF24`) dirty dot when **Draft** is modified (matching the sidebar).
    2. **Unified inline banner slot** (collapsed when empty; non-blocking, borderless): hosts at most the highest-priority actionable banners stacked cleanly — (a) `EACCES` udev setup banner with `Copiar comando` (`69-husky-hailstorm.rules`) + `Verificar novamente`, (b) **Apply** failure banner with `Tentar novamente`, (c) storage/quarantine warnings from [ADR-0003](../adr/0003-xdg-multi-file-json-storage-and-profile-bundles.md), and (d) passive `"Modo Personalizado inativo"` callout on `RGB per-key`.
    3. **Interactive 69-key photo-overlay stage** (`StageTransform::fit`, `assets/husky-hailstorm-stage.png`, `2080×1170` embedded PNG, soft elliptical studio glow `#F2F2F4 @ 6%`).
    4. **4-card telemetry footer** (`grid-cols-4`, borderless `ag-card` `#131316`, `rounded-lg`, screen-specific metrics).
  - **Right Floating Inspector Card (`376px` fixed, `ag-card` `#131316`, `rounded-xl` `16px`, `0px` border, `20px` padding):** Centralized in the app shell across all 5 screens and vertically structured with whitespace separation (no internal horizontal divider rules above the footer or between **Settings** sections):
    - Pinned section header.
    - Vertically scrollable control body (shared borderless dark scrollbar: transparent rail, `0px` border, subtle hover thumb).
    - Pinned **3-action footer** on Screens 1–4 (`Descartar`, `Salvar`, white primary `Aplicar no Teclado`; disabled actions use dimmed `#08080A` `~50%` fill with muted text and no hover change). **Omitted on Screen 5 (`Configurações`)**, where controls are immediate app preferences or confirmation-gated **Factory Reset**.

### 3.2 Keyboard Shortcuts & Draft Undo/Redo

- `Ctrl+S`: Save active **Draft** (and dirty **Macro** edits on `Macros`) to disk. Works offline; disabled when clean.
- `Ctrl+Enter`: Trigger full **Apply** to **Keyboard** (disabled when disconnected, `EACCES`, or mid-**Apply**).
- `Ctrl+Z` / `Ctrl+Shift+Z` (and `Ctrl+Y`): In-session Undo/Redo stack (up to 50 snapshots) for the active **Profile** **Draft** (covering **Lighting**, **Per-Key Map** strokes, and **Key Binding** edits; reset when switching **Profiles** or discarding).
- `Esc`: Cancels active key-capture, trigger-key pick mode, color-picker expansion, or open confirmation modal. **Suppressed while actively recording a Macro** so `Esc` can be recorded as a **Macro Event**.

### 3.3 Confirmation Modals & Guardrails

All blocking guardrails use centered borderless dark obsidian modal cards (`ag-card` `#131316`, `rounded-lg` `12px`, soft dark drop shadow over a dimmed backdrop):

1. **Dirty Profile switch:** `Salvar e trocar` / `Descartar e trocar` (reverts **Live Preview** LEDs if active) / `Cancelar`.
2. **Dirty Macro switch:** `Salvar macro` / `Descartar` / `Cancelar`.
3. **Dirty app close:** `Salvar e sair` / `Descartar e sair` / `Cancelar`.
4. **Dirty Profile export:** `Salvar e exportar` / `Cancelar`.
5. **Zero-`Fn` Base Layer warning on Apply:** Non-blocking warning when applying a **Profile** whose **Base Layer** has zero `Fn` **Key Bindings** (`Aplicar mesmo assim` / `Cancelar`).
6. **Delete referenced Macro:** Lists affected **Profiles** and confirms reverting those **Key Bindings** to `Default` (`Excluir e restaurar teclas` / `Cancelar`).
7. **Software Factory Reset:** Explains that host **Profiles** and **Macro Library** remain untouched while the **Keyboard** is overwritten with factory defaults (`Restaurar teclado` / `Cancelar`).

---

## 4. Custom `iced 0.14.0` Core Controls

1. **Interactive 69-Key Stage (`Variant A`)**:
   - Single `StageTransform::fit(bounds)` drives WGSL UVs, `tiny-skia` fallback drawing, hit-testing (including the 6-vertex L-polygon for ISO `Enter` at `(3, 14)`), and pill placement.
   - `wgpu` primary backend executes the WGSL Multiply + crevice-luminance underglow shader (`smoothstep(0.84, 0.30, lum)`, 2-rect SDF union for ISO `Enter`).
   - Automatic `tiny-skia` CPU fallback (`matches!(renderer, iced::Renderer::Secondary(_))`) draws `Canvas::Frame::draw_image` + dual-layer `SrcOver` key polygons with no user action required.
2. **Inline Collapsible HSV/Hex Color Picker** (shared by `Iluminação` and `RGB per-key`):
   - Collapsed row (`#08080A` Level-2 card) displays color preview swatch, `#RRGGBB` monospace readout, and Level-3 `Alterar` / `Edit` toggle button (`#1A1B20`).
   - Clicking `Alterar` (or the swatch) expands a borderless inline panel (`#08080A` Level-2 card) directly beneath the row containing: a borderless 2D Saturation/Value canvas square, borderless horizontal Hue bar, and validated editable `#RRGGBB` text input (`#131316` Level-3 fill, borderless at rest, `1px` red `#F87171` outline when invalid, subtle `#35363F` focus ring when focused).
   - Default state: **collapsed** on `Iluminação`; **expanded by default** (or session-remembered) on `RGB per-key`.
   - Dragging SV/Hue emits debounced (`~80–100 ms`) **Live Preview** updates when connected; discrete swatch clicks emit immediately.
   - Below the row sit **6 curated preset swatches**: Pure White (`#FFFFFF`), Ice Cyan (`#38BDF8`), Electric Indigo (`#6366F1`), Violet (`#A855F7`), Coral Red (`#F43F5E`), and Amber (`#F59E0B`). Unselected swatches render borderless; the active swatch keeps a `2px` white selection ring.
3. **Discrete 5-Step Sliders (`0..=4`)**: `3px` flat track (`#26272D` unfilled, `#F2F2F4` filled) + `12px` `#F2F2F4` circular thumb with `2px #08080A` border, snapping to integer firmware steps (`0..=4`).
4. **Pill Toggle Switches (`36 × 20px`, borderless track)**: `#FFFFFF` track / `#08080A` knob when ON; `#1A1B20` track / `#8A8C94` knob when OFF.

---

## 5. Screen-by-Screen Specification

### Screen 1 — `Iluminação` / `Lighting` (`01-iluminacao.html`)

**Stitch → Hardware Reconciliation**
- Replace 4 placeholder effects (`Efeito A..D`) with all **15 verified Lighting Effects** (`0x0A` 14 IDs + `10 = Custom`).
- Remove `Direção do Efeito` (`p[12]` ignored by firmware) and `Atenuar em ociosidade` (no firmware opcode).
- Add **Color Mode** (`Cor Fixa` / `Arco-íris` → `p[16] colourful`) for the 13 animated effects (including `Neon (3)`, verified to honor static RGB).
- Map top-right LED power toggle to `bright = 0` (`p[14] on = 0` is ignored by firmware; toggling OFF saves the previous non-zero `1..=4` brightness in memory and toggling ON restores it).

**Inspector Controls (top to bottom)**
1. **Header:** `Iluminação Global` / `Global Lighting` + global LED power switch (`bright > 0`).
2. **Lighting Effects (`Modo de Luz` / `Lighting Effect`, `15 modos`):** Compact 2-column scrollable grid of all 15 effects (exact IDs and capabilities below). Selecting `Personalizado (Per-Key)` (`10`) displays a compact `"Editar teclas →"` button jumping to Screen 2.
3. **Color Mode (`Modo de Cor` / `Color Mode`):** 2-way segmented control (`Cor Fixa` / `Arco-íris` · `Fixed Color` / `Rainbow`). Hidden/disabled on `Static (0)` and `Custom (10)`.
4. **Base Color (`Cor Base & Paleta` / `Base Color & Palette`):** Collapsible inline HSV/Hex picker + 6 curated preset swatches. Shown whenever `Static (0)` is selected or `Color Mode == Fixed Color`; dimmed/hidden when `Rainbow` or `Custom (10)` is active.
5. **Sliders:**
   - `Intensidade LED` / `Brightness`: discrete `0..=4` (`Desligado`, `25%`, `50%`, `75%`, `100%`). Setting `0` flips the top-right power switch OFF.
   - `Cadência` / `Speed`: discrete `0..=4` displayed as `Nível 1..5` (`Level 1..5`). Hidden/disabled on `Static (0)` and `Custom (10)`.
6. **Pinned Footer:** `Descartar` · `Salvar` · `Aplicar no Teclado`.

**15 Verified Lighting Effects**

| Wire ID | `en-US` Name | `pt-BR` Name | Brightness (`0..=4`) | Speed (`0..=4`) | Fixed RGB | Rainbow (`colourful`) |
| :---: | :--- | :--- | :---: | :---: | :---: | :---: |
| `0` | Static | Estático | Yes | No | Yes | No (`0`) |
| `1` | Breath | Respiração | Yes | Yes | Yes | Yes |
| `2` | Wave *(default)* | Onda | Yes | Yes | Yes | Yes |
| `3` | Neon | Neon | Yes | Yes | Yes | Yes |
| `4` | Radar | Radar | Yes | Yes | Yes | Yes |
| `6` | Reactive | Reativo | Yes | Yes | Yes | Yes |
| `7` | Aurora | Aurora | Yes | Yes | Yes | Yes |
| `8` | Ripple | Ondulação | Yes | Yes | Yes | Yes |
| `9` | Twinkle | Cintilar | Yes | Yes | Yes | Yes |
| `10` | Custom (Per-Key) | Personalizado | Yes | No | Per-Key (`0x09`) | No (`0`) |
| `11` | Cross | Cruzado | Yes | Yes | Yes | Yes |
| `12` | Speed Respond | Resposta Rápida | Yes | Yes | Yes | Yes |
| `14` | Auto Ripple | Ondulação Auto | Yes | Yes | Yes | Yes |
| `15` | Striation | Estrias | Yes | Yes | Yes | Yes |
| `16` | Fireworks | Fogos | Yes | Yes | Yes | Yes |

**Stage Behavior & 4 Telemetry Cards**
- **Stage:** Representative static preview (zero idle animation ticks): `bright == 0` shows unlit white photo; `Static` shows uniform base-color tint; `Custom` shows the **Per-Key Map** (clicking stage jumps to `RGB per-key`); the 13 animated effects render a static horizontal rainbow gradient when `colourful = true` or uniform base-color wash when `colourful = false`, scaled by brightness. Live hardware animation runs on the physical **Keyboard** via default-ON **Live Preview**.
- **Footer cards:** `Efeito Ativo` (`Active Effect`) · `Cor` (`Color`: `#RRGGBB` / `Arco-íris` / `Por tecla`) · `Intensidade` (`Brightness`: `Desligado` / `25%–100%`) · `Cadência` (`Speed`: `Nível 1–5` / `—`).

---

### Screen 2 — `RGB per-key` / `Per-Key RGB` (`02-rgb-per-key.html`)

**Stitch → Hardware Reconciliation**
- Correct `68 Teclas` → **`69` Physical Keys** everywhere.
- Remove `Camada de Iluminação` (`Base Estática` / `Reativa ao Toque`) — `0x09` is strictly static per-key RGB. Replace it with a 3-way **Tool** selector (`Pintar` / `Borracha` / `Conta-gotas`).
- **Passive inspection rule:** Opening the `RGB per-key` tab displays the **Profile**'s saved **Per-Key Map** *without* mutating the **Draft** if the active **Lighting Effect** is not `Custom`. The inline stage banner displays `"Efeito atual: <Effect> — pintar ativa Personalizado"` with an `"Ativar Personalizado"` button; the first paint, erase, zone-color, or apply-all action automatically switches the **Draft**'s **Lighting Effect** to `Custom (10)`.

**Inspector Controls (top to bottom)**
1. **Header:** `RGB per-key` / `Per-Key RGB` + `Limpar` / `Clear All` (sets all 69 keys to `#000000`).
2. **Tool (`Ferramenta` / `Tool`):** 3-way segmented control — `Pintar` (`Paint`), `Borracha` (`Erase`), `Conta-gotas` (`Eyedropper`, auto-returns to `Pintar` after sampling).
3. **Quick Zones (`Zonas Rápidas` / `Quick Zones`, 2×2 grid):** Clicking a zone **selects** its keys on the stage without overwriting colors yet; picking a color or swatch immediately paints the active selection:
   - `WASD`: `W`, `A`, `S`, `D` (`4` keys).
   - `Setas` / `Arrows`: `↑`, `←`, `↓`, `→` (`4` keys).
   - `Números` / `Numbers`: `1`–`0`, `-`, `=` (`12` keys).
   - `Modificadores` / `Modifiers`: `Esc`, `Tab`, `CapsLk`, `LShift`, `RShift`, `LCtrl`, `Win`, `LAlt`, `RAlt`, `Fn`, `RCtrl`, `Backspace`, `Enter` (`13` keys).
4. **Selection Card (`Seleção Atual` / `Current Selection`):** Shows selected key legend / Quick Zone name / `N teclas` + `Aplicar em Tudo` / `Fill All` button (paints all 69 keys with active color).
5. **Key Color (`Cor da Tecla` / `Key Color`):** Inline HSV/Hex color picker (expanded by default on this screen) + 6 curated preset swatches. Changing color paints the current selection immediately if keys are selected.
6. **Brightness (`Intensidade LED` / `Brightness`):** Shared discrete `0..=4` slider.
7. **Pinned Footer:** `Descartar` · `Salvar` · `Aplicar no Teclado`.

**Stage Behavior & 4 Telemetry Cards**
- **Stage:** **Variant A** WGSL Multiply + crevice underglow rendering the 69-key **Per-Key Map** with hover/selection outlines. When `bright == 0`, renders a dim `35%` preview plus a subtle `"LEDs desligados"` chip so users can still paint while LEDs are off.
  - Left-click / left-drag applies the active tool (`Pintar` paints active color; `Borracha` clears to `#000000`; `Conta-gotas` samples color and switches back to `Pintar`).
  - Right-click / right-drag always erases (`#000000`).
  - `Shift+Click` toggles keys in/out of multi-selection without painting.
- **Footer cards:** `Seleção` (`Selection`) · `Teclas Acesas` (`Lit Keys`: `N / 69`) · `Cor Ativa` (`Active Color`: `#RRGGBB`) · `Ferramenta` (`Tool`: `Pintar` / `Borracha` / `Conta-gotas`).

---

### Screen 3 — `Remapeamento` / `Key Bindings` (`03-remapeamento.html`)

**Stitch → Hardware Reconciliation**
- Remove `Magic Fn` and `Atalho de Sistema` (unverified opcodes).
- Enforce the hardware **2-modifier cap** on `0x18` (`[0x13, mod1, mod2, key]`) and disallow binding `Fn` on the **FN Layer**.
- Reflect verified **FN Layer** firmware precedence ([wire-protocol-verified.md §2.3](../hardware/wire-protocol-verified.md)): the **34 firmware-reserved factory `Fn` keys** (`Esc`, `1`–`=`, `Del`, `Q`, `P`, `´`, `Home`, `A`–`K`, `PgUp`, `↑`, `PgDn`, `Win`, `Fn`, `←`, `↓`, `→`) render as dimmed read-only lock chips on **FN Layer** and open read-only in the inspector; the remaining **35 keys** are freely programmable.

**Inspector Controls (top to bottom)**
1. **Header:** `Remapeamento & Fn` / `Key Bindings & Fn` + `Restaurar Camada` / `Reset Layer` (reverts all keys on the active **Layer** to `Default`).
2. **Layer Switcher (`Camada de Edição` / `Layer`):** 2-way segmented control (`Camada Base` / `Camada FN`).
3. **Selected Key Card (`Tecla de Origem → Destino`):** Shows selected **Physical Key** stock legend, matrix coordinate (`R#·C#`), current target summary, and HID usage hex (e.g. `0x39`).
   - *When a firmware-reserved key is selected on **FN Layer***: displays a read-only info card explaining its hardcoded factory shortcut (e.g. `Fn + 1 → F1 — reservado pelo firmware`) and disables sections 4–6 below.
4. **Target Category (`Nova Função` / `Action Category`):** 5 selectable categories:
   - **`Tecla / Atalho` (`Key / Combo`)**: Dual key picker — `"Capturar tecla"` button (captures next physical key press, `Esc` cancels) **plus** searchable categorized dropdown covering standard ABNT2 keys, `F1–F24`, Numpad, Navigation (`PrtSc`, `ScrLk`, `Pause`, `Ins`, `End`), and bare modifiers.
     - **Combined Modifiers (`Modificadores Combinados`, `máx. 2`):** 4 modifier toggles (`Ctrl`, `Shift`, `Alt`, `Win`) + compact `Esq / Dir` (`Left / Right`) side toggle (`0xE0..=0xE7`). Once 2 modifiers are active, remaining unselected toggles disable automatically with an inline `máx. 2` indicator.
   - **`Fn`**: Assigns `[0x01, 0x00, 0x00, 0x00]` (e.g. `CapsLk → Fn`). Disabled on **FN Layer**.
   - **`Mídia` (`Media`)**: Picker over all **15 verified WitMod consumer actions** (`0x10` Volume +, `0x11` Volume −, `0x12` Mute, `0x13` Play/Pause, `0x14` Next Track, `0x15` Previous Track, `0x16` Stop, `0x17` Media Player, `0x20` Search, `0x23` Browser/Home, `0x30` Calculator, `0x32` My Computer, `0x34` Email, `0x38` Display Brightness +, `0x39` Display Brightness −).
   - **`Mouse`**: Picker over 7 actions (`Left Click`, `Right Click`, `Middle Click`, `Back`, `Forward`, `Wheel Up`, `Wheel Down`).
   - **`Macro`**: Picker over the shared **Macro Library** displaying `X / 10 slots` budget for the active **Profile**. If `10 / 10` slots are already occupied by other keys, prevents binding an 11th key with an inline slot-limit message (rebinding an already macro-bound key to a different **Macro** is allowed).
5. **Quick Key Actions:** 2-column row — `Desativar Tecla` (`Disable Key`, `[0,0,0,0]`) and `Restaurar Padrão` (`Reset Key`, restores `Default`).
6. **Pinned Footer:** `Descartar` · `Salvar` · `Aplicar no Teclado`.

**Stage Behavior & 4 Telemetry Cards**
- **Stage:** Neutral white **Keyboard** photo (maximizing badge contrast) + **Variant A** obsidian pills on every non-default **Key Binding** on the active **Layer** + dimmed lock chips on the 34 firmware-reserved keys when on **FN Layer**. Clicking any key selects and inspects it.
- **Footer cards:** `Camada Ativa` (`Active Layer`: `Base` / `FN`) · `Tecla Selecionada` (`Selected Key`: `Legend · R#C#`) · `Função Destino` (`Target Action`) · `Alterações` (`Changes`: `N teclas · M/10 macros`).

---

### Screen 4 — `Macros` (`04-macros.html`)

**Stitch → Hardware Reconciliation**
- Reflect the **shared Macro Library** ([ADR-0001](../adr/0001-host-owned-profiles-and-full-apply.md)): **Macros** live in `macros.json` and can be bound to 0, 1, or multiple **Physical Keys** across **Base Layer** and **FN Layer** (max **10 Macro Slots** per **Profile**).
- Expand `Modo de Execução` from 3 modes to all **4 verified Playback Modes** (`1×`, `N×` `2–255`, `Segurar`, `Alternar`).
- Enforce the **62 Macro Event** cap and plain `0..=9999 ms` post-event delays (no leading delay; keyboard HID usages + Left/Right/Middle mouse buttons only).
- Use the **unified 3-action footer** (`Descartar` / `Salvar` / `Aplicar no Teclado`) for both dirty **Macro** edits (`macros.json`) and active **Profile** **Draft** edits (`profiles/<uuid>.json`), avoiding duplicate stacked `Salvar` buttons. Switching to another **Macro** while the current one is dirty prompts `Salvar macro` / `Descartar` / `Cancelar`.

**Inspector Controls (top to bottom)**
1. **Header:** `Editor de Macros` / `Macro Editor` + `+ Nova` (`+ New`) and `Gravar` / `Parar` (`Record` / `Stop`).
2. **Macro Library List (`Lista de Macros` / `Macro Library`):** Scrollable list showing **Macro** name, event count (`N/62`), and inline rename / duplicate / delete actions (deleting a referenced **Macro** triggers the affected-profiles warning modal).
3. **Profile Trigger Card (`Atribuída neste perfil` / `Assigned in Profile`, replacing single `Tecla Gatilho`):**
   - Header shows `X / 10 slots` budget for the active **Profile**.
   - Chip list of every **Physical Key** currently bound to this **Macro** in the active **Profile** (e.g., `Base · PgUp ×`, `FN · W ×`), where `×` unbinds back to `Default`.
   - Inline `Base / FN` target-layer pill + `"Atribuir tecla"` (`Assign Key`) button entering stage pick-key mode (disabled when `10 / 10` slots are full).
4. **Recording Bar (visible when `Gravar` is active):**
   - Recording indicator + `N / 62 eventos` counter + `Parar gravação` button (auto-stops cleanly at `62 / 62`).
   - Delay mode toggle: `Atraso real` (`Real Timing`) vs `Atraso fixo` (`Fixed Delay`, default `20 ms`).
   - **Dedicated borderless Mouse Capture Box** (`"Clique aqui para gravar cliques do mouse — Esq / Dir / Meio"`): keyboard key down/up events capture window-wide while recording, whereas Left/Right/Middle mouse clicks capture **only inside this box** (communicating idle, hovered, and pressed states via tonal fill shifts rather than a border stroke) so clicking `Parar gravação` or scrolling never records an accidental click.
5. **Recorded Sequence (`Sequência Gravada` / `Event Sequence`, `N / 62 eventos`):**
   - Scrollable list of **Macro Events** (`01 · ↓ Key · 25 ms`, `02 · ↑ Key · 0 ms`, `03 · ↓ Mouse Left · 15 ms`).
   - Each row supports inline post-event delay editing (`0..=9999 ms`, clamped), move up/down, and delete.
   - Footer actions inside sequence card: `+ Adicionar evento` (`+ Add Event` — manual key or Left/Right/Middle mouse down/up) and `Limpar eventos` (`Clear Events`).
6. **Playback Mode (`Modo de Execução` / `Playback Mode`):** 4-way segmented control:
   - `1×` (`Play Once`, mode `0`)
   - `N×` (`Repeat N Times`, mode `1`) — reveals inline numeric stepper/input (`2..=255`)
   - `Segurar` (`While Held`, mode `3`)
   - `Alternar` (`Toggle`, mode `2`)
7. **Pinned Footer:** `Descartar` · `Salvar` · `Aplicar no Teclado`.

**Stage Behavior & 4 Telemetry Cards**
- **Stage:** Neutral white photo highlighting every **Physical Key** bound to the selected **Macro** in the active **Profile** with a bright amber **Variant A** pill (`#FBBF24`), plus dimmed pills for keys bound to *other* **Macros** so all used **Macro Slots** are visible at a glance. While `"Atribuir tecla"` is active, shows an unobtrusive prompt (`"Clique em uma tecla para atribuir '<Macro>' (Camada Base/FN) — Esc para cancelar"`) and respects firmware-reserved **FN Layer** lockouts.
- **Footer cards:** `Macro Ativa` (`Active Macro`) · `Atribuições` (`Triggers`: key summary or `N teclas`) · `Eventos` (`Events`: `N / 62`) · `Slots do Perfil` (`Profile Slots`: `X / 10`).

---

### Screen 5 — `Configurações` / `Settings` (`05-configuracoes.html`)

**Stitch → Hardware Reconciliation**
- **Completely omit** all 6 unverified Stitch hardware controls (`Taxa de Polling`, `Tempo de Debounce`, `Anti-Ghosting (NKRO)`, `Bloquear Tecla Win`, `Suspensão de LEDs`, `Atualizar FW`) — no fake or disabled placeholder controls.
- Omit the pinned 3-action **Draft** footer on this screen (app preferences apply/persist immediately to `state.json`; **Factory Reset** is confirmation-gated).

**Inspector Controls (3 sections)**
1. **Hardware & Diagnóstico (`Hardware & Diagnostics`):**
   - Verified `0x0D` firmware string (`WM32W5152,01,KB,EZ,MK69_JLRGB,1.04` or `—` when disconnected).
   - USB identity (`4A4C:E987`) and active `hidraw` path (`/dev/hidrawN` or `—`).
   - Current **Sync State** + informational `last_applied` profile & timestamp from `state.json`.
   - **udev permission card:** Displays green `OK` when accessible, or `Sem permissão HID (EACCES)` with the self-contained copyable `69-husky-hailstorm.rules` (`MODE="0660", TAG+="uaccess"`) shell command (`Copiar comando`) and `Verificar novamente` (`Re-check`) button (per [ADR-0004](../adr/0004-linux-packaging-and-udev-distribution.md); also expandable for manual troubleshooting).
2. **Preferências do App (`App Preferences`):**
   - **Live Preview (`Prévia ao Vivo`):** Pill switch (default ON, persisted in `state.json` `live_preview_enabled`).
   - **Language (`Idioma` / `Language`):** 2-way segmented toggle (`Português (BR)` / `English (US)`, persisted in `state.json` `locale`).
   - **Config Directory (`Pasta de Configuração`):** Read-only monospace path (`$XDG_CONFIG_HOME/hhailstorm/`) with `Copiar caminho` (`Copy Path`) button.
   - **Graphics Backend (`Renderizador`):** Read-only diagnostic readout (`wgpu (GPU)` or `tiny-skia (CPU fallback)`).
3. **Manutenção & Sobre (`Maintenance & About`):**
   - **`Reset de Fábrica` (`Factory Reset`):** Confirmation-gated button (disabled when disconnected or mid-**Apply**) that writes the verified factory baseline (`Wave`, all 69 factory **Key Bindings** across both **Layers**, cleared **Macro Slots**) to the **Keyboard** without modifying host **Profiles** or the **Macro Library**, transitioning **Sync State** to `OutOfSync`.
   - **About card:** App version, repository link, and license summary (`MIT` + `OFL-1.1` font attribution referencing `THIRD_PARTY_LICENSES.md`).

**Stage Behavior & 4 Telemetry Cards**
- **Stage:** Passive live preview of the active **Profile**'s **Lighting** (identical to Screen 1, non-interactive).
- **Footer cards:** `Firmware` (`1.04` / `—`) · `Dispositivo` (`4A4C:E987 · hidrawN` / `—`) · `Renderizador` (`wgpu` / `tiny-skia`) · `Prévia ao Vivo` (`Ativada` / `Desativada`).

---

## 6. Additive `state.json` Note

To support the runtime `pt-BR` / `en-US` language toggle (Section 2), `state.json` ([ADR-0003](../adr/0003-xdg-multi-file-json-storage-and-profile-bundles.md)) includes one optional field:

- `"locale"`: `"pt-BR"` | `"en-US"` | `null` (omitted / `null` = auto-detect from `LC_ALL` / `LC_MESSAGES` / `LANG`).
