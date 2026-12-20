---
name: "Hailstorm Monochrome"
description: "A studio-grade, monochromatic light design system for precision mechanical keyboard configuration."
---

## Overview

Hailstorm Monochrome embodies quiet hardware precision—stripped of visual noise so the physical white 65% mechanical keyboard remains the unmistakable centerpiece. Inspired by Swiss industrial design and laboratory instruments, the interface pairs crisp alabaster and pure white surfaces with deep charcoal ink, hairline structural dividers, and tabular monospace readouts. Designed for mechanical keyboard enthusiasts and daily power users who want immediate clarity over keymaps, Fn layers, and per-key lighting without gamer-style visual clutter.

## Colors

The palette is strictly monochromatic, built on cool neutral grays and pure ink-black primaries. Surface elevation is achieved through subtle tonal steps between pure white (`#FFFFFF`) and studio alabaster (`#FDF8F8` / `#F7F3F2`), allowing the white keyboard hardware to sit naturally on the stage.

- **Primary:** Deep ink (`#000000` in light mode) reserved for active mode switches, selected keys, and primary save actions.
- **Surface Hierarchy:** Pure white (`#FFFFFF`) for the hardware stage and elevated control cards; warm-cool alabaster (`#FDF8F8` / `#F1EDED`) for the workspace canvas and recessed inspector wells.
- **Outline & Hairlines:** Subtle neutral borders (`#C8C5CB` / `#77767B`) define keycap boundaries, layer matrices, and control groups without heavy drop shadows.

```yaml
colors:
  light:
    primary: "#000000"
    on-primary: "#FFFFFF"
    primary-container: "#1B1B1E"
    on-primary-container: "#858387"
    secondary: "#5F5E5F"
    on-secondary: "#FFFFFF"
    secondary-container: "#E5E1E3"
    on-secondary-container: "#656465"
    tertiary: "#000000"
    on-tertiary: "#FFFFFF"
    tertiary-container: "#1D1B16"
    on-tertiary-container: "#88837C"
    error: "#BA1A1A"
    on-error: "#FFFFFF"
    error-container: "#FFDAD6"
    on-error-container: "#93000A"
    background: "#FDF8F8"
    on-background: "#1C1B1C"
    surface: "#FDF8F8"
    surface-dim: "#DDD9D9"
    surface-bright: "#FDF8F8"
    surface-container-lowest: "#FFFFFF"
    surface-container-low: "#F7F3F2"
    surface-container: "#F1EDED"
    surface-container-high: "#EBE7E7"
    surface-container-highest: "#E5E2E1"
    on-surface: "#1C1B1C"
    surface-variant: "#E4E1E7"
    on-surface-variant: "#47464B"
    outline: "#77767B"
    outline-variant: "#C8C5CB"
    inverse-surface: "#313030"
    inverse-on-surface: "#F4F0EF"
    inverse-primary: "#C8C5CA"
  dark:
    primary: "#C8C5CA"
    on-primary: "#303033"
    primary-container: "#18181B"
    on-primary-container: "#828184"
    secondary: "#C9C6C7"
    on-secondary: "#313031"
    secondary-container: "#474648"
    on-secondary-container: "#B7B4B6"
    tertiary: "#CBC6BD"
    on-tertiary: "#33302A"
    tertiary-container: "#1A1813"
    on-tertiary-container: "#85817A"
    error: "#FFB4AB"
    on-error: "#690005"
    error-container: "#93000A"
    on-error-container: "#FFDAD6"
    background: "#141313"
    on-background: "#E5E2E1"
    surface: "#141313"
    surface-dim: "#141313"
    surface-bright: "#3A3939"
    surface-container-lowest: "#0E0E0E"
    surface-container-low: "#1C1B1C"
    surface-container: "#201F20"
    surface-container-high: "#2B2A2A"
    surface-container-highest: "#353435"
    on-surface: "#E5E2E1"
    surface-variant: "#47464B"
    on-surface-variant: "#C8C5CB"
    outline: "#919095"
    outline-variant: "#47464B"
    inverse-surface: "#E5E2E1"
    inverse-on-surface: "#313030"
    inverse-primary: "#5F5E61"
```

## Typography

A three-role technical type system: **Afacad Flux** for clean geometric headings, **Instrument Sans** for crisp UI labels and inspector controls, and **Source Code Pro** for keycodes, Fn layer bindings, hex/luminance values, and firmware telemetry.

```yaml
typography:
  display-lg:
    fontFamily: "Afacad Flux"
    fontSize: 36px
    fontWeight: 600
    lineHeight: 44px
    letterSpacing: -0.5px
  display-lg-mobile:
    fontFamily: "Afacad Flux"
    fontSize: 28px
    fontWeight: 600
    lineHeight: 34px
    letterSpacing: -0.25px
  headline-lg:
    fontFamily: "Afacad Flux"
    fontSize: 24px
    fontWeight: 600
    lineHeight: 30px
    letterSpacing: -0.25px
  headline-md:
    fontFamily: "Afacad Flux"
    fontSize: 18px
    fontWeight: 600
    lineHeight: 24px
    letterSpacing: -0.1px
  title-md:
    fontFamily: "Instrument Sans"
    fontSize: 15px
    fontWeight: 600
    lineHeight: 20px
    letterSpacing: 0px
  body-md:
    fontFamily: "Instrument Sans"
    fontSize: 13px
    fontWeight: 400
    lineHeight: 20px
    letterSpacing: 0px
  label-lg:
    fontFamily: "Instrument Sans"
    fontSize: 13px
    fontWeight: 500
    lineHeight: 18px
    letterSpacing: 0.1px
  label-sm:
    fontFamily: "Instrument Sans"
    fontSize: 12px
    fontWeight: 600
    lineHeight: 16px
    letterSpacing: 0.4px
  mono-md:
    fontFamily: "Source Code Pro"
    fontSize: 12px
    fontWeight: 500
    lineHeight: 16px
    letterSpacing: 0px
  mono-sm:
    fontFamily: "Source Code Pro"
    fontSize: 12px
    fontWeight: 500
    lineHeight: 14px
    letterSpacing: 0.2px
```

## Layout & Spacing

Desktop-first studio workspace built on a 12-column fluid grid inside a 1280px–1440px viewport. The top bar anchors hardware connection status and primary actions; the upper-left/center stage showcases the Husky Hailstorm keyboard at generous scale with interactive key selection overlays; and a dedicated right-hand inspector rail (360px) houses Fn layer mapping and per-key lighting controls. A strict 4px/8px spacing rhythm keeps controls dense enough for power-user utility while preserving breathing room around the hardware.

```yaml
spacing:
  gutter-xs: 4px
  gutter-sm: 8px
  gutter-md: 16px
  gutter-lg: 24px
  gutter-xl: 32px
  section: 40px
  page-margin: 24px
```

## Elevation & Depth

Elevation relies on **Tonal Layering and Crisp Hairlines** rather than drop shadows. The main workspace canvas sits on `surface` (`#FDF8F8`), while the keyboard stage and inspector panel rise to `surface-container-lowest` (`#FFFFFF`) bounded by `1px` `outline-variant` (`#C8C5CB`) borders. Interactive keycaps and active segmented controls use solid `primary` (`#000000`) fills with `on-primary` (`#FFFFFF`) text to create unmistakable focal contrast without color noise.

## Shapes

Controlled, architectural geometry matching the chamfered aluminum/polycarbonate housing of the Husky Hailstorm keyboard. Outer panels use `md` (`8px`) corners, buttons and inputs use `DEFAULT` (`6px`), and keycap/badge chips use `sm` (`4px`).

```yaml
rounded:
  sm: 4px
  DEFAULT: 6px
  md: 8px
  lg: 12px
  xl: 16px
  full: 9999px
```

## Motion & Micro-interaction

Motion is tactile and instantaneous, echoing the actuation of a linear mechanical switch. Keycap selection, layer switching, and slider feedback respond within `100ms` with no overshoot or bounce.

```yaml
motion:
  state-change:
    duration: 100ms
    delay: 0ms
    timingFunction: ease-out
  surface-enter:
    duration: 180ms
    delay: 0ms
    timingFunction: cubic-bezier(0.2, 0, 0, 1)
  surface-exit:
    duration: 120ms
    delay: 0ms
    timingFunction: cubic-bezier(0.3, 0, 1, 1)
```

## Voice & Content Strategy

- **Tone of voice:** Precise, laconic, hardware-authentic. Avoid marketing fluff ("Elevate your typing").
- **Capitalisation:** Sentence case for section titles and actions; uppercase monospace or `label-sm` for keycodes (`ESC`, `FN + A`, `PLAY/PAUSE`).
- **Button and action labels:** Clear verb-noun labels (`Apply to Keyboard`, `Reset Layer`, `Sync Firmware`).
- **Numbers & units:** Always use tabular monospace for polling rate (`1000 Hz`), brightness (`75%`), speed (`40 ms`), and key coordinates (`R2 · C04`).

## Components

Component implementations live as individual HTML sticker sheet files in
`components/`. Each file contains the canonical, styled HTML components with
`<!-- COMPONENT: name -->` comment markers. Read each file before use.

- **Button** → `@components/button.html` — `button-primary`, `button-icon`, `button-with-icon`
- **Card** → `@components/card.html` — `card-elevated`, `card-action`, `card-interactive`, `card-interactive-2`
- **Slider** → `@components/slider.html` — `slider-continuous`, `slider-discrete`, `slider-range`
- **Tabs** → `@components/tabs.html` — `tabs-horizontal`, `tabs-with-icon`
- **Toggle** → `@components/toggle.html` — `toggle-standard`, `toggle-label`, `toggle-description`
