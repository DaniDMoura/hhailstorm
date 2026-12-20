# Husky Hailstorm Configurator — Google Stitch Design Export

Exported via Stitch MCP from project [`14223328547499564066`](https://stitch.google.com/projects/14223328547499564066) (**Husky Hailstorm Configurator GUI**, `DESIGN_V2`, last updated `2026-12-20T04:21:35Z`).

## Directory layout

- [`stitch-project.json`](./stitch-project.json) — Machine-readable index of project metadata, Stitch node IDs, HTML exports, rendered screenshots, and design system files.
- [`screens/`](./screens/) — Verbatim HTML exports downloaded from Stitch (`1920×1080`, `pt-BR`, inline Tailwind config + interactive toggle scripts).
  - [`01-iluminacao.html`](./screens/01-iluminacao.html)
  - [`02-rgb-per-key.html`](./screens/02-rgb-per-key.html)
  - [`03-remapeamento.html`](./screens/03-remapeamento.html)
  - [`04-macros.html`](./screens/04-macros.html)
  - [`05-configuracoes.html`](./screens/05-configuracoes.html)
- [`screenshots/`](./screenshots/) — `1920×1080` PNG renders captured from the exported screen HTML using headless Chromium (substituting `assets/husky-hailstorm.png` for Stitch's auth-gated `lh3.googleusercontent.com/aida/...` cutout URL so the white 65% ABNT2 keyboard renders on stage).
  - [`01-iluminacao.png`](./screenshots/01-iluminacao.png)
  - [`02-rgb-per-key.png`](./screenshots/02-rgb-per-key.png)
  - [`03-remapeamento.png`](./screenshots/03-remapeamento.png)
  - [`04-macros.png`](./screenshots/04-macros.png)
  - [`05-configuracoes.png`](./screenshots/05-configuracoes.png)
- [`DESIGN.md`](./DESIGN.md) & [`design-system/`](./design-system/) — Exported Stitch Design System canvas node (`Husky Hailstorm — Design System` / *Hailstorm Monochrome*), including [`tokens.json`](./design-system/tokens.json), [`manifest.json`](./design-system/manifest.json), and component sticker sheets under [`design-system/components/`](./design-system/components/).

> **Important theme note:** All 5 active screens implement the **`hailstorm-antigravity` dark theme** (embedded in each screen's inline `tailwind.config.js`), whereas the attached Stitch Design System node (`DESIGN.md`) describes an earlier light theme (*Hailstorm Monochrome*). The active screen tokens are summarized below.

## Active visual language (`hailstorm-antigravity`)

### Shell & layout geometry (`1920×1080` desktop)
- **Outer shell**: `bg-ag-shell` (`#131315`), `p-4`, `gap-4`, horizontal flex (`max-w-[1920px]`).
- **Left navigation sidebar**: Fixed `260px` width (`py-3 px-2`): app title + version readout, 5 section nav buttons, hairline divider (`#222329`), and profile/slot list (`Memória Interna`).
- **Main obsidian panel**: Fluid (`flex-1`), `bg-ag-panel` (`#08080A`), `rounded-xl` (`16px`), `p-8`, `gap-8`, split horizontally into:
  - **Keyboard stage** (fluid): top bar (interactive `Conectado`/`Desconectado` status pill on left, hardware summary pill on right), centered white Husky Hailstorm 65% ABNT2 cutout (`max-w-[1040px]`) over a soft elliptical radial glow (`rgba(242,242,244,0.08)`) with dual drop-shadow, and a 4-column telemetry card footer (`grid-cols-4 gap-3`).
  - **Right inspector rail**: Fixed `410px` width, `bg-ag-surface` (`#141417`), `rounded-xl` (`16px`), `p-6`, vertical flex with section-specific controls at top and sticky 2-column footer actions (`Descartar` / `Limpar` + white primary `Salvar no Teclado`).

### Color tokens
| Token | Hex | Usage |
|---|---|---|
| `ag-shell` | `#131315` | Window background & left sidebar backdrop |
| `ag-panel` | `#08080A` | Main stage container & recessed control inputs/cards |
| `ag-surface` | `#141417` | Right inspector rail, top pills, bottom telemetry cards |
| `ag-surface-elevated` | `#1B1C21` | Selected nav item, active segmented/list option |
| `ag-surface-hover` | `#222329` | Hover state for controls & sidebar divider |
| `ag-border` | `#26272D` | Slider track & subtle borders |
| `ag-border-strong` | `#35363F` | Strong hairline border |
| `ag-text` | `#F2F2F4` | Primary foreground text & filled slider progress |
| `ag-text-muted` | `#8A8C94` | Secondary labels, inactive nav/options, muted telemetry |
| `ag-primary` | `#FFFFFF` | Primary CTA fill (`Salvar no Teclado`), active toggle track |
| `ag-on-primary` | `#08080A` | Primary CTA text, active toggle knob |
| Status accent | Tailwind `emerald-400` / `red-400` | `Conectado` / `Desconectado` dot and label |

### Typography & radii
- **UI font**: `Inter` (`400`, `500`, `600`) — `headline-md` `16/22`, `title-md` `14/20`, `body-md`/`label-lg` `13/18`, `body-sm`/`label-sm` `12/16`.
- **Monospace font**: `Spline Sans Mono` (`400`, `500`) — `mono-md` `12/16`, `mono-sm` `12/14`, `tabular-nums` for sliders/readouts.
- **Border radii**: `sm: 4px`, `DEFAULT: 6px`, `md: 8px`, `lg: 12px`, `xl: 16px`, `full: 9999px`.
- **Custom controls**: Minimal flat range sliders (`3px` filled track + `12px` circular thumb with `2px` `#08080A` border), pill switches (`36×20px`), segmented grids, no heavy box-shadows except keyboard stage glow/drop-shadow.

## Screen inventory

| # | Screen | Stitch node ID | Key inspector controls & footer telemetry |
|---|---|---|---|
| 1 | **Iluminação** ([HTML](./screens/01-iluminacao.html) · [PNG](./screenshots/01-iluminacao.png)) | `node_10603532951454479849` | Global LED power toggle, effect mode list (`Modo de Luz`), hex color picker + 6 quick swatches, 3-way direction selector (`Esquerda` / `Centro` / `Direita`), `Intensidade LED` & `Cadência` sliders, `Atenuar em ociosidade` toggle, `Descartar` / `Salvar no Teclado`. Footer: `Efeito Ativo`, `Cor Base`, `Intensidade`, `Cadência`. |
| 2 | **RGB per-key** ([HTML](./screens/02-rgb-per-key.html) · [PNG](./screenshots/02-rgb-per-key.png)) | `node_16113121205704839069` | `Limpar` action, 2×2 quick-zone buttons (`WASD`, `Setas`, `Números`, `Modificadores`), current key/zone readout + `Aplicar em Tudo`, key color picker + 6 swatches, 2-way layer switch (`Base Estática` / `Reativa ao Toque`), `Intensidade LED` slider, `Descartar` / `Salvar no Teclado`. Footer: `Zona Selecionada`, `Teclas Mapeadas`, `Cor Ativa`, `Modo da Camada`. |
| 3 | **Remapeamento** ([HTML](./screens/03-remapeamento.html) · [PNG](./screenshots/03-remapeamento.png)) | `node_6458464679840170918` | `Restaurar Camada` action, layer switcher (`Camada Base` / `Camada Fn`), `Tecla de Origem → Destino` + `Keycode` readout, 4 function categories (`Tecla Padrão`, `Magic Fn`, `Mídia / Macro`, `Atalho de Sistema`), 4 modifier toggles (`Ctrl`, `Shift`, `Alt`, `Win`), `Desativar Tecla` / `Limpar Tecla`, `Descartar` / `Salvar no Teclado`. Footer: `Camada Ativa`, `Tecla Selecionada`, `Função Destino`, `Alterações`. |
| 4 | **Macros** ([HTML](./screens/04-macros.html) · [PNG](./screenshots/04-macros.png)) | `node_9312073206380122304` | `+ Nova` & `Gravar` buttons, macro list (`Lista de Macros`), trigger key card (`Tecla Gatilho` + `Definir`), recorded event list (`Pressionar` / `Atraso` / `Soltar`), 3-way execution mode (`1x` / `Segurar` / `Alternar`), `Limpar` / `Salvar no Teclado`. Footer: `Macro Ativa`, `Tecla Gatilho`, `Eventos`, `Repetição`. |
| 5 | **Configurações** ([HTML](./screens/05-configuracoes.html) · [PNG](./screenshots/05-configuracoes.png)) | `node_15912509005040856119` | Firmware readout, 4-way polling rate (`125`/`250`/`500`/`1000 Hz`), debounce slider (`1–16 ms`), `Anti-Ghosting (NKRO)` & `Bloquear Tecla Win` toggles, LED sleep timeout row, `Atualizar FW` & `Reset de Fábrica`, `Descartar` / `Salvar no Teclado`. Footer: `Taxa de Polling`, `Debounce`, `Anti-Ghosting`, `Firmware`. |

## Notable observations for downstream decisions

- **Design-vs-hardware deltas to resolve in UI spec & domain model**:
  - Sidebar shows `Memória Interna` (`Slot 01`, `Slot 02`), whereas firmware is write-only with no onboard multi-profile slots (profiles must be host-managed).
  - `RGB per-key` displays `68 Teclas` (physical ABNT2 Husky Hailstorm has 69 keys) and a `Reativa ao Toque` per-key toggle (hardware `0x09` is static per-key RGB; reactive effects live under global `0x07`).
  - `Remapeamento` lists `Magic Fn` and 4 simultaneous modifier toggles (`Ctrl`/`Shift`/`Alt`/`Win`), whereas protocol research confirmed no `Magic Fn` opcode and at most 2 combined modifiers per `0x18` entry.
  - `Configurações` includes polling rate, debounce, NKRO, Win lock, LED sleep, firmware update, and factory reset — none of which have verified HID opcodes in the baseline/`dragonize` protocol.
  - Stage currently renders a static keyboard photograph cutout rather than interactive per-key hit targets/LED overlays (needed in the native Rust configurator for per-key RGB, remapping, and macro trigger selection).
