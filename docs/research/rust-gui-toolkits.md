# Native Rust GUI Toolkits for Linux Wayland Custom-Canvas Desktop Apps

> **Research ticket**: [`#3`](https://github.com/DaniDMoura/hhailstorm/issues/3) (Part of Wayfinder map [`#1`](https://github.com/DaniDMoura/hhailstorm/issues/1))  
> **Verified against primary sources**: `2026-12-20`  
> **Target use case**: Native Linux Rust desktop configurator for the **Husky Hailstorm 65% ABNT2** (`0x4A4C:0xE987`) — 69-key ABNT2 interactive keyboard layout with per-key RGB glow/preview, hover/selection/multi-select drag-painting, custom Google Stitch visual design (rounded cards, dark/light palette, color picker, sliders, smooth transitions), Arch/Wayland HiDPI first while remaining portable for open-source Linux distribution.

---

## Executive Comparison Matrix

All versions, publish dates, licenses, and technical capabilities below were verified directly against each project's official GitHub repository (`Cargo.toml`, `LICENSE*`, source tree, releases) and `crates.io` metadata on `2026-12-20`.

| Dimension | `iced` | `gtk4-rs` + `relm4` | `slint` | `egui` + `eframe` | `gpui` (+ `gpui_platform`) |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Latest stable crate** | `iced 0.14.0` (`2025-12-07`; `0.15.0-dev` active on `master`) | `gtk4 0.11.5` (`2026-09-20`), `relm4 0.11.0` (`2026-04-08`) | `slint 1.19.1` (`2026-11-24`) | `egui` / `eframe 0.38.1` (`2026-12-15`) | `gpui` / `gpui_platform 0.3.0` (`2026-12-09`) |
| **License (SPDX)** | `MIT` | `MIT` (`gtk4`), `Apache-2.0 OR MIT` (`relm4`); system GTK4 is `LGPL-2.1-or-later` | `GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-4.0` | `MIT OR Apache-2.0` | `Apache-2.0` (standalone repo `zed-industries/gpui`) |
| **Recent `crates.io` downloads (90d)** | ~1.16M | ~2.51M (`gtk4`), ~616K (`relm4`) | ~1.72M | ~13.73M (`egui`), ~11.25M (`eframe`) | ~618K (`gpui`), ~154K (`gpui_platform`) |
| **UI paradigm** | Elm-inspired declarative Rust (`view` / `update`) | Retained widget tree (`gtk4`) + Elm-like components (`relm4`) | Declarative `.slint` DSL compiled to Rust | Immediate-mode Rust (`Ui` / `Painter` each frame) | Hybrid retained entities + Tailwind-like Flexbox/Grid `div()` + low-level `canvas()` |
| **2D keyboard canvas & RGB glow** | `widget::canvas` (`lyon` paths, linear gradients, `Cache`); **no per-path blur/radial gradient in `Frame`**, but `Quad`/`Container` has `Shadow { blur_radius }` and `widget::Shader` supports WGSL | `gtk4::DrawingArea` (Cairo CPU) or GPU `GtkSnapshot`/`GskRenderNode` (`append_outset_shadow`, `append_radial_gradient`, `append_path`) or CSS-styled widgets | No imperative 2D canvas; idiomatic approach is declarative `for` + `Rectangle` with native `drop-shadow-blur` / `drop-shadow-color` + `TouchArea` (`pointer-event`) | `egui::Painter` + `RectShape { corner_radius, blur_width, stroke }` for direct glow + `allocate_rect(..., Sense::click_and_drag())` | `div()` Flexbox/Grid keys OR `gpui::canvas()` with `Window::paint_shadows` (`BoxShadow` blur+spread), `paint_quad`, `paint_path` |
| **Built-in color picker / high-level controls** | Sliders, pick lists, buttons, text inputs built in; **no built-in color picker** (custom or `iced_aw`) | Full desktop widget set + `gtk4::ColorDialog` (system picker); custom inline picker straightforward via Cairo/Snapshot | `std-widgets` has `Slider`, `ComboBox`, `Switch`, `SpinBox`, etc.; **no built-in color picker** | **Built-in HSV/RGB `color_picker`**, `Slider`, `DragValue`, `ComboBox`, etc. | **No high-level widgets in `gpui` core** (only `div`, `canvas`, `svg`, `img`, `uniform_list`); relies on custom widgets or third-party `gpui-component` (`longbridge/gpui-kit`, `Apache-2.0`, `1.0.0`) |
| **Linux GPU renderer** | `wgpu` (`27.0` in `0.14.0`, `30` on `master`) — Vulkan / GLES | GSK Vulkan (default on modern Wayland) & NGL/OpenGL | `FemtoVG` (OpenGL/GLES default, or WGPU via `renderer-femtovg-wgpu`), optional `Skia` (Vulkan/GL), experimental `Vello` | `wgpu 30` (default) or `glow` (OpenGL via `glutin`) | `gpui_renderer_wgpu` (`wgpu 31.0.1` — Vulkan / GLES) |
| **Built-in CPU software fallback** | **Yes** (`tiny-skia` in `0.14.0`; `vello-cpu` on `0.15.0-dev` `master`) | **Yes** (GSK `cairo` software renderer) | **Yes** (`renderer-software`, includes `BoxShadow` blur/drop-shadow support) | **No built-in CPU rasterizer** (relies on Mesa `llvmpipe`/`lavapipe` if no GPU) | **No built-in CPU rasterizer** (relies on `wgpu` CPU adapter such as Mesa `lavapipe`/`llvmpipe`) |
| **Wayland & fractional scaling** | `winit 0.30` (`wayland`, `wayland-dlopen`, `wayland-csd-adwaita`) | First-class native GTK4 Wayland (`wp_fractional_scale_v1`, `wp_viewport`, `gtk_snapshot_set_snap`) | `winit 0.31.0-beta.5` (`wayland`, `wayland-csd-adwaita`, `smithay-clipboard`; `accesskit_winit` temporarily disabled on `winit 0.31`) | `winit 0.30.13` (`wayland`, `smithay-clipboard`, `accesskit_winit 0.34.2`) | Custom native Wayland client (`calloop` + `wayland-client` + `wp_fractional_scale_v1` + `wp_viewport`, `dlopen`) |
| **Linux runtime system deps** | Minimal `dlopen`: `libxkbcommon`, `wayland`, `vulkan-loader` (or `libGL`); pure Rust text (`cosmic-text`) | Heavy dynamic C stack: `libgtk-4`, `libglib-2.0`, `libgio-2.0`, `libpango-1.0`, `libcairo`, `libgraphene-1.0`, `libgdk_pixbuf-2.0` (+ optional `libadwaita`) | Moderate: `fontconfig`, `wayland`/`libxkbcommon`/`xcb` (dlopen via winit), `libGL`/`EGL` (or pure software); optional Qt/Skia if enabled | Minimal: `libxkbcommon`, `wayland`/`xcb`, `vulkan-loader`/`libGL`, `fontconfig` (loaded via `fontconfig-dlopen`!) | Moderate: `fontconfig`, `wayland`, `libxkbcommon`, `libxcb`, `libxkbcommon-x11`, `vulkan-icd-loader` (+ optional `xdg-desktop-portal`) |
| **Custom Stitch design fidelity** | **High** — closure-based widget styling, zero OS chrome enforced, built-in `Animation` API (`0.14.0`) | **Medium–High** — full GTK CSS (`border-radius`, `box-shadow`, `transition`), but must override default theme rules and avoid `libadwaita` HIG constraints | **Very High** — `.slint` is designed for bespoke designs, first-class gradients, shadows, rounded cards, and declarative `animate` transitions | **Low–Medium** — single-pass immediate mode + utility-first widget visuals require significant effort to match bespoke web/Stitch card layouts cleanly | **Very High** — Tailwind-like Flexbox/Grid (`taffy`), CSS-like `BoxShadow` (inset + outset blur/spread), hover states, `AnimationExt`, crisp custom styling |

---

## Key Ecosystem Surprises Surfaced (Late-2026 Primary Sources)

Before choosing a toolkit in ticket [`#7`](https://github.com/DaniDMoura/hhailstorm/issues/7), five important shifts verified in primary sources contradict older 2024–2025 commentary:

1. **`gpui` is now a standalone Apache-2.0 crate on `crates.io` (`0.3.0`) using `wgpu` on Linux.**  
   GPUI was extracted from `zed-industries/zed` into [`zed-industries/gpui`](https://github.com/zed-industries/gpui) under `Apache-2.0` (no GPLv3 contagion from Zed), published on `crates.io` (`gpui 0.3.0` and `gpui_platform 0.3.0`, `2026-12-09`), and its Linux renderer is now `gpui_renderer_wgpu` (`wgpu 31.0.1`) rather than `blade`. However, `gpui` remains pre-1.0 with no MSRV guarantee, tracks latest stable Rust, ships no high-level widgets in core (necessitating custom widgets or third-party [`longbridge/gpui-kit`](https://github.com/longbridge/gpui-kit) / `gpui-component`), and notes upstream `calloop` / `khronos-egl` `[patch.crates-io]` workarounds in its README.
2. **`iced 0.14.0` added reactive rendering, built-in `Animation` (`lilt`), and headless E2E testing — while `master` (`0.15.0-dev`) is migrating CPU fallback from `tiny-skia` to `vello-cpu`.**  
   However, `iced 0.14.0`'s `canvas::Frame` only supports `Gradient::Linear` (radial gradients are marked `TBD` in `core/src/gradient.rs`) and has no per-path drop-shadow/blur API on `Frame` itself — meaning per-key RGB glow in `iced` is best implemented via layered `Quad`s with `Shadow { blur_radius }` (custom `Widget` / `Container` grid), concentric alpha-blended paths in `Canvas`, or a `wgpu` `widget::Shader`.
3. **`slint 1.19.1` supports `BoxShadow` (drop shadow & inner shadow) in both FemtoVG and its pure-Rust software renderer, but its `winit` backend pins `winit = "=0.31.0-beta.5"` with `accesskit_winit` disabled.**  
   Also, Slint's licensing remains a real open-source nuance: while your own source files can be MIT/Apache-2.0, distributing the combined binary under a free license requires either **GPLv3** for the combined work OR the **Royalty-free 2.0** license (which mandates visible Slint attribution via `AboutSlint` / splash screen + a "Made with Slint" badge on your download page).
4. **`egui 0.38.1` completely modernized its text stack (`harfrust` + `skrifa` + `vello_cpu` + `fontique` with `fontconfig-dlopen`).**  
   Older criticisms of `egui`'s `ab_glyph` text shaping are obsolete, and `epaint::RectShape` includes `blur_width` directly for key glow. The real remaining trade-offs for `egui` are immediate-mode layout friction for bespoke Stitch designs and the lack of a built-in CPU software fallback.
5. **`gtk4-rs 0.11.5` / `relm4 0.11.0` support up to GTK `4.26` / GNOME `51`, with native Wayland fractional scaling and GSK Vulkan, at the cost of dynamic C library ABI coupling.**  
   Enabling newer `gtk4` Cargo feature flags (e.g., `v4_14` for `GskPath` or `v4_16`+) raises the minimum runtime `libgtk-4` version required on users' Linux distributions unless distributed via Flatpak.

---

## Detailed Toolkit Analysis

### 1. `iced`

- **Primary sources**:
  - Repository: [`iced-rs/iced`](https://github.com/iced-rs/iced) (MIT, pushed `2026-12-16`)
  - Latest stable release: [`0.14.0`](https://github.com/iced-rs/iced/releases/tag/0.14.0) (`2025-12-07`, [`crates.io/crates/iced`](https://crates.io/crates/iced)); `master` is `0.15.0-dev` ([`Cargo.toml`](https://github.com/iced-rs/iced/blob/master/Cargo.toml))
  - Manifests & modules inspected: [`Cargo.toml` (`0.14.0`)](https://github.com/iced-rs/iced/blob/0.14.0/Cargo.toml), [`widget/src/canvas.rs`](https://github.com/iced-rs/iced/blob/0.14.0/widget/src/canvas.rs), [`widget/src/canvas/program.rs`](https://github.com/iced-rs/iced/blob/0.14.0/widget/src/canvas/program.rs), [`graphics/src/geometry/frame.rs`](https://github.com/iced-rs/iced/blob/0.14.0/graphics/src/geometry/frame.rs), [`graphics/src/geometry/path.rs`](https://github.com/iced-rs/iced/blob/0.14.0/graphics/src/geometry/path.rs), [`core/src/gradient.rs`](https://github.com/iced-rs/iced/blob/0.14.0/core/src/gradient.rs), [`core/src/shadow.rs`](https://github.com/iced-rs/iced/blob/0.14.0/core/src/shadow.rs), [`core/src/animation.rs`](https://github.com/iced-rs/iced/blob/0.14.0/core/src/animation.rs), [`renderer/src/fallback.rs`](https://github.com/iced-rs/iced/blob/0.14.0/renderer/src/fallback.rs), [`winit/Cargo.toml`](https://github.com/iced-rs/iced/blob/0.14.0/winit/Cargo.toml), [`DEPENDENCIES.md`](https://github.com/iced-rs/iced/blob/master/DEPENDENCIES.md)

#### 1.1 Custom interactive 2D canvas
- `iced::widget::Canvas` (behind the `canvas` feature) exposes an Elm-friendly `Program` trait with `update(&self, state, event, bounds, cursor) -> Option<Action<Message>>`, `draw(...) -> Vec<Geometry>`, and `mouse_interaction(...)`.
- `canvas::Frame` provides `Path::rounded_rectangle`, `Path::circle`, `fill`, `stroke`, `fill_text` (via `cosmic-text`), `draw_image`, `draw_svg`, `with_clip`, transforms, and `canvas::Cache` so static keyboard geometry does not re-tessellate on every pointer hover.
- Multi-select painting and drag-selection are clean: `Program::State` tracks pointer-down / drag state locally while emitting domain `Message`s (e.g., `PaintKey(KeyId)`, `SelectKeys(Vec<KeyId>)`) on hit-test transitions.
- **RGB glow caveat**: In `iced 0.14.0`, `core::gradient::Gradient` only implements `Gradient::Linear` (`Radial` and `Conical` are explicitly documented as `TBD` in `core/src/gradient.rs`), and `canvas::Frame` has no built-in drop-shadow/Gaussian blur primitive. However, `iced` gives two strong alternatives:
  1. `iced_core::Shadow { color, offset, blur_radius }` is natively supported on renderer `Quad`s (used by `Container` or a custom `Widget` calling `renderer.fill_quad`), which renders true GPU blurred glows behind each rounded keycap while still allowing full custom layout and mouse drag-painting!
  2. `iced::widget::Shader` (behind the `wgpu` feature) allows a custom WGSL shader for animated RGB lighting effects, though it does not run under the CPU software fallback.

#### 1.2 Linux Wayland, HiDPI, fractional scaling & system dependencies
- Uses `winit 0.30` in `0.14.0` (`iced_winit/Cargo.toml` enables `winit/wayland`, `winit/wayland-dlopen`, `winit/wayland-csd-adwaita`, and `window_clipboard/wayland` by default; `master` moves to a maintained `iced-rs/winit` fork with explicit `wayland-dlopen` and `wayland-decorations` features).
- **Renderer + fallback**: `iced_renderer::fallback::Renderer<Primary, Secondary>` pairs `iced_wgpu` (`wgpu 27.0` in `0.14.0`, `wgpu 30` on `master` — Vulkan/GLES) with an automatic CPU software fallback (`iced_tiny_skia` via `softbuffer` in `0.14.0`, transitioning to `iced_vello_cpu` on `0.15.0-dev` `master`).
- **System dependencies**: Per `DEPENDENCIES.md`, Linux builds require zero C GUI toolkits at compile time; at runtime, `libxkbcommon`, `wayland` (or `libX11`/`libXcursor`/`libXi`), and `vulkan-loader` (or `libGL`) are loaded via `dlopen`. Text shaping (`cosmic-text`) and SVG (`resvg`) are pure Rust. Arch/AUR and portable Linux tarballs/AppImages have a very small runtime dependency surface.
- **HiDPI / fractional scaling**: Handled via `winit`'s Wayland `wp_fractional_scale_v1` integration; `0.14.0` also added the default `crisp` feature (`#2969`) for pixel-snapped quads. Note that `winit` Wayland client-side decorations (`sctk-adwaita`) are used on compositors without server-side decorations (such as GNOME), while tiling compositors like Hyprland/Sway suppress CSD cleanly.

#### 1.3 Custom design fidelity
- `iced` draws 100% of its widgets itself with zero OS-enforced styling. Every built-in widget (`container`, `button`, `slider`, `toggler`, `pick_list`, `scrollable`, `text_input`, `tooltip`, `table`, `grid`) accepts a style closure (`Fn(&Theme, Status) -> Style`) controlling exact fill, border radius, border color, and `Shadow`.
- `0.14.0` introduced a first-class `iced::Animation` API (built on `lilt`) with easing curves, durations, and reactive rendering (`#2662`, `#2757`) so transitions do not burn CPU when idle.
- `0.14.0` also added `linux-theme-detection` (via `mundy`) for automatic dark/light mode detection, plus headless and E2E testing (`iced_test` / `iced_tester`).
- **Missing widget**: No built-in color picker widget in `iced` core (`widget/src/lib.rs`). Implementing a custom Stitch-styled HSV/hex color picker in `iced` requires either a small custom `Canvas`/`Widget` (~150–250 LOC) or an external crate like `iced_aw` (which can lag behind `iced` releases).

#### 1.4 Licensing, open-source friendliness & ecosystem health
- **License**: Pure **`MIT`** — maximum open-source compatibility with zero copyleft or attribution-badge restrictions.
- **Ecosystem health**: ~32.3k GitHub stars, ~1.16M recent `crates.io` downloads, actively maintained (pushed `2026-12-16`), backed by real-world Linux desktop adoption (notably System76's COSMIC desktop environment).
- **Caveat**: Still pre-1.0 (`0.14.0`, with breaking API changes between minor releases such as `0.13` → `0.14`, ~12–15 month cadence between major minor releases). Pinning `0.14.0` is stable for v1, with straightforward Elm architecture (`Model` / `Message` / `update` / `view`) that keeps UI cleanly decoupled from HID I/O via `Task` and `Subscription`.

---

### 2. `gtk4-rs` / `relm4`

- **Primary sources**:
  - Repositories: [`gtk-rs/gtk4-rs`](https://github.com/gtk-rs/gtk4-rs) (MIT, pushed `2026-12-15`) and [`Relm4/Relm4`](https://github.com/Relm4/Relm4) (`Apache-2.0 OR MIT`, pushed `2026-12-18`)
  - Latest stable releases: [`gtk4 0.11.5`](https://github.com/gtk-rs/gtk4-rs/releases/tag/0.11.5) (`2026-09-20`, [`crates.io/crates/gtk4`](https://crates.io/crates/gtk4)); `relm4 0.11.0` (`2026-04-08`, tag [`v0.11.0`](https://github.com/Relm4/Relm4/tree/v0.11.0), [`crates.io/crates/relm4`](https://crates.io/crates/relm4))
  - Manifests & docs inspected: [`gtk4/Cargo.toml`](https://github.com/gtk-rs/gtk4-rs/blob/main/gtk4/Cargo.toml), [`gtk4-rs/README.md`](https://github.com/gtk-rs/gtk4-rs/blob/main/README.md), [`Relm4/Cargo.toml`](https://github.com/Relm4/Relm4/blob/main/Cargo.toml), [`Relm4/README.md`](https://github.com/Relm4/Relm4/blob/main/README.md), GTK4 official docs (`docs.gtk.org` for GDK Wayland `wp_fractional_scale_v1`, GSK Vulkan renderer, and GTK CSS)

#### 2.1 Custom interactive 2D canvas
- Three native paths exist for the 69-key ABNT2 keyboard canvas:
  1. **`gtk4::DrawingArea` + Cairo + PangoCairo**: Mature 2D vector canvas with subpixel/antialiased rounded rects, radial gradients for RGB glow, crisp Pango typography (including ABNT2 legends like `Ç`, `~`, `´`), and `EventControllerMotion` + `GestureDrag` / `GestureClick` for hover and multi-select drag-painting. Caveat: Cairo draws on CPU and uploads a texture each redraw (still fast for 69 keys, though less efficient at 60+ fps continuous RGB animation previews).
  2. **Custom `gtk4::Widget` subclass implementing `WidgetImpl::snapshot` (`gtk4::Snapshot` + `gsk4::RenderNode`)**: GPU-accelerated scene graph with native `append_outset_shadow`, `append_rounded_clip`, `append_radial_gradient`, `append_layout` (Pango text), and `append_path` (GTK 4.14+). Delivers smooth 60–120 fps RGB glows directly on GSK's Vulkan/GL pipeline, at the cost of more GObject subclassing boilerplate (`glib::subclass`).
  3. **`gtk4::GLArea`**: Raw OpenGL context for custom shaders (overkill unless needed).

#### 2.2 Linux Wayland, HiDPI, fractional scaling & system dependencies
- **Wayland & HiDPI maturity**: Best-in-class on Linux. GTK4's `gdk4-wayland` backend natively implements `wp_fractional_scale_v1` and `wp_viewport`, tracks exact fractional scale via `GdkSurface:scale`, and snaps logical coordinates to physical pixels (`gtk_snapshot_set_snap`) to avoid blurry borders/text.
- **Renderer + fallback**: GSK supports **Vulkan** (modern Wayland default), **NGL/OpenGL**, and **Cairo** (built-in CPU software fallback), selectable automatically or via `GSK_RENDERER`.
- **System dependencies & packaging**: Dynamically links C libraries (`libgtk-4`, `libglib-2.0`, `libgio-2.0`, `libpango-1.0`, `libcairo`, `libgraphene-1.0`, `libgdk_pixbuf-2.0`, plus `libadwaita-1` if enabled).
  - On **Arch Linux / AUR**, `gtk4` is a standard system package, so binaries are tiny and native integration (IME, portals, clipboard, accessibility, fractional scaling) is rock-solid.
  - For **distro-agnostic Linux packaging**, dynamically linking GTK4 creates ABI version pinning: `gtk4/Cargo.toml` gates APIs behind `v4_10`..`v4_26` (`gnome_42`..`gnome_51`), so enabling `v4_16` breaks older Ubuntu LTS/Debian stable hosts unless shipped as a **Flatpak** (which `Relm4` explicitly encourages via `relm4-template`). Static single-binary Linux releases are impractical.

#### 2.3 Custom design fidelity
- GTK4 includes a powerful CSS engine (`gtk4::CssProvider`) supporting `border-radius`, `box-shadow`, linear/radial `background-image` gradients, custom `@define-color` palettes, and CSS `transition` animations.
- **Caveat for bespoke Stitch designs**:
  - If you pull in `libadwaita`, it intentionally enforces GNOME HIG styling and discourages heavy custom reskinning.
  - Using plain `gtk4` + `relm4` (without `libadwaita`) allows custom Stitch styling via `CssProvider` with `STYLE_PROVIDER_PRIORITY_APPLICATION`, **but** GTK CSS is a widget-oriented subset of web CSS (no CSS Flexbox/Grid — layout uses `GtkBox`/`GtkGrid`/`GtkOverlay`), and you must explicitly reset or override default GTK theme styles on buttons/sliders/entries so user desktop themes don't leak into and break the bespoke Stitch aesthetic.
- Includes system `gtk4::ColorDialog`, though an inline Stitch color picker would still be built as a custom widget.

#### 2.4 Licensing, open-source friendliness & ecosystem health
- **License**: `gtk4-rs` is **`MIT`**, `relm4` is **`Apache-2.0 OR MIT`**, and dynamically linked system GTK4/GLib/Cairo are **`LGPL-2.1-or-later`** — fully compatible with permissive MIT/Apache-2.0 open-source apps.
- **Ecosystem health**: Very mature and actively maintained (`gtk4 0.11.5` in Sep 2026, ~2.51M recent downloads; `relm4 0.11.0` in Apr 2026, ~616K recent downloads).
- **Ergonomics**: Raw `gtk4-rs` requires GObject reference-counting (`clone!` macros, subclassing boilerplate); `relm4` significantly improves ergonomics with Elm-inspired `Component`s and the `view!` macro, though mixing custom `Snapshot`/`DrawingArea` GObject code with `relm4` still exposes underlying GTK4/GObject concepts.

---

### 3. `slint`

- **Primary sources**:
  - Repository: [`slint-ui/slint`](https://github.com/slint-ui/slint) (pushed `2026-12-20`)
  - Latest stable release: [`v1.19.1`](https://github.com/slint-ui/slint/releases/tag/v1.19.1) (`2026-11-24`, [`crates.io/crates/slint`](https://crates.io/crates/slint))
  - Manifests, licensing & source inspected: [`LICENSE.md`](https://github.com/slint-ui/slint/blob/master/LICENSE.md), [`FAQ.md`](https://github.com/slint-ui/slint/blob/master/FAQ.md), [`api/rs/slint/Cargo.toml`](https://github.com/slint-ui/slint/blob/master/api/rs/slint/Cargo.toml), [`internal/backends/winit/Cargo.toml`](https://github.com/slint-ui/slint/blob/master/internal/backends/winit/Cargo.toml), [`internal/backends/selector/lib.rs`](https://github.com/slint-ui/slint/blob/master/internal/backends/selector/lib.rs), [`internal/renderers/femtovg/lib.rs`](https://github.com/slint-ui/slint/blob/master/internal/renderers/femtovg/lib.rs), [`internal/renderers/software/lib.rs`](https://github.com/slint-ui/slint/blob/master/internal/renderers/software/lib.rs), [`docs/building.md`](https://github.com/slint-ui/slint/blob/master/docs/building.md), `docs.slint.dev`

#### 3.1 Custom interactive 2D canvas
- **No imperative 2D canvas API**: Slint does not expose an HTML5-style immediate `Canvas` context in `.slint` markup. Instead, there are two idiomatic approaches:
  1. **Declarative element scene (strong fit for a 69-key keyboard)**: Bind a `VecModel<KeyData>` from Rust and render all 69 keys with `for key in root.keys : Rectangle { x; y; width; height; border-radius; background; drop-shadow-blur; drop-shadow-color; Text { ... } }`. Both FemtoVG (`FemtovgBoxShadowCache`) and the software renderer (`process_drop_shadow` / `process_inner_shadow`) natively render rounded drop shadows — giving crisp per-key RGB glow and declarative `animate background, drop-shadow-color { duration: 120ms; }` transitions out of the box. For hover + multi-select drag-painting across keys, a single parent `TouchArea` covering the keyboard uses `pointer-event` / `moved` (`mouse-x`, `mouse-y`) to invoke a Rust hit-test callback without fighting per-key pointer grabs!
  2. **Pixel buffer / custom texture**: Render via `tiny-skia` into `slint::SharedPixelBuffer` (`slint::Image::from_rgba8`) or render into a WGPU/GL texture via `RenderingNotifier` (more boilerplate and loses declarative `Text` crispness unless scaled manually).
- Slint also provides declarative `Path` elements for arbitrary SVG-style vector geometry.

#### 3.2 Linux Wayland, HiDPI, fractional scaling & system dependencies
- **Backends & renderers**: Default Linux desktop build (`api/rs/slint/Cargo.toml`) enables `backend-default` (`winit`, or `Qt` only if `backend-qt` is explicitly enabled and `qmake` is present), `renderer-femtovg` (OpenGL/GLES via `glutin`), and `renderer-software` (built-in pure-Rust CPU fallback via `softbuffer`). Optional renderers include `renderer-femtovg-wgpu` (`wgpu 31`), `renderer-skia` (Vulkan/GL/CPU — pulls C++ Skia), and experimental `renderer-vello` (`wgpu 30`).
- **Wayland status**: `internal/backends/winit/Cargo.toml` pins `winit = "=0.31.0-beta.5"`, enabling `winit/wayland`, `winit/wayland-csd-adwaita`, `smithay-clipboard`, and `softbuffer/wayland-dlopen`.
  - **Notable caveat found in source**: `accesskit_winit` is currently commented out in `internal/backends/winit/Cargo.toml` (`# accesskit_winit is disabled until it supports winit 0.31`), so Linux Wayland accessibility via `winit` is temporarily reduced until upstream `accesskit_winit` updates.
- **System dependencies**: Per `docs/building.md`, Linux `winit` + `femtovg`/`software` builds need `fontconfig`, `libxkbcommon`, `libxcb` (not needed if compiling `backend-winit-wayland` only), `libGL`/`EGL` for FemtoVG, and `openssl` (optional `ksni` D-Bus tray is enabled by default via `system-tray`, easily disabled via `default-features = false`). No C++ toolchain is needed unless enabling `renderer-skia` or `backend-qt`.

#### 3.3 Custom design fidelity
- **Very high visual fidelity**: The `.slint` DSL was built specifically for custom-designed interfaces — rounded cards, linear/radial gradients, inner/outer `drop-shadow-*`, `clip`, states/transitions, and `animate` property curves map almost 1-to-1 to Figma/Stitch specs.
- Built-in `std-widgets` includes `Button`, `CheckBox`, `ComboBox`, `ProgressIndicator`, `Slider`, `SpinBox`, `Spinner`, `Switch`, `LineEdit`, `TabWidget`, `ScrollView`, `ListView` — styled with selectable themes or trivially replaced by custom `.slint` components with zero platform widget fighting.
- **Missing widget**: No built-in color picker in `std-widgets` (must be composed in `.slint` with gradients + `TouchArea` + Rust HSV math, which is clean and self-contained).
- **Ergonomics trade-off**: Introducing a second language (`.slint` DSL compiled at build time via `slint-build` or `slint!`) adds IDE tooling requirements and a Rust↔Slint data-bridging boundary (`ModelRc`, `SharedString`, `Weak<AppWindow>`, `invoke_from_event_loop` for background HID updates), though the `live-preview` feature gives fast visual iteration.

#### 3.4 Licensing, open-source friendliness & ecosystem health
- **License (CRITICAL for open-source distribution)**: Per `LICENSE.md` and `FAQ.md`, Slint is **triple-licensed** (`GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-4.0`; `crates.io` lists `3.0` on `1.19.1`):
  - **Under GPLv3**: Free for open-source apps; your own source modules may remain MIT/Apache-2.0, **but the distributed work as a whole must be licensed under GPLv3** (`FAQ.md#my-mit-licensed-program-links-to-slint-gplv3-under-what-license-can-i-release-the-entire-work-ie-my-program-combined-with-slint`).
  - **Under Royalty-free 2.0**: Free for desktop apps without GPL copyleft, **provided** you fulfill two attribution requirements: (1) display `AboutSlint` in an About dialog or splash screen, and (2) display the "Made with Slint" attribution badge on a public webpage where binaries are downloaded (`FAQ.md#what-obligations-do-i-need-to-fulfil-to-use-the-royalty-free-license`), and never use it in embedded systems.
  - **Bottom line**: Completely usable for an open-source Linux desktop configurator (especially if GPLv3 is acceptable, or if attribution under Royalty-free 2.0 is acceptable), **but noticeably more restrictive** than MIT/Apache-2.0 toolkits (`iced`, `egui`, `gpui`, `gtk4-rs`/`relm4`).
- **Ecosystem health**: Only candidate at **`1.x` semantic versioning** (`1.19.1`, released roughly every 1–2 months, ~25.1k GitHub stars, ~1.72M recent `crates.io` downloads), backed by SixtyFPS GmbH with strong commercial sustainability and stable API guarantees.

---

### 4. `egui` / `eframe`

- **Primary sources**:
  - Repository: [`emilk/egui`](https://github.com/emilk/egui) (`MIT OR Apache-2.0`, pushed `2026-12-18`)
  - Latest stable release: [`0.38.1`](https://github.com/emilk/egui/releases/tag/0.38.1) (`2026-12-15`, [`crates.io/crates/egui`](https://crates.io/crates/egui), [`crates.io/crates/eframe`](https://crates.io/crates/eframe))
  - Manifests & modules inspected: root [`Cargo.toml`](https://github.com/emilk/egui/blob/main/Cargo.toml), [`crates/eframe/Cargo.toml`](https://github.com/emilk/egui/blob/main/crates/eframe/Cargo.toml), [`crates/eframe/README.md`](https://github.com/emilk/egui/blob/main/crates/eframe/README.md), [`crates/egui/Cargo.toml`](https://github.com/emilk/egui/blob/main/crates/egui/Cargo.toml), [`crates/epaint/Cargo.toml`](https://github.com/emilk/egui/blob/main/crates/epaint/Cargo.toml), [`crates/epaint/src/shapes/rect_shape.rs`](https://github.com/emilk/egui/blob/main/crates/epaint/src/shapes/rect_shape.rs), [`crates/egui/src/widgets/`](https://github.com/emilk/egui/tree/main/crates/egui/src/widgets)

#### 4.1 Custom interactive 2D canvas
- **Extremely ergonomic immediate-mode canvas**: `ui.allocate_painter(size, Sense::click_and_drag())` gives a `(Response, Painter)` pair in a few lines of Rust.
- `epaint::RectShape` natively includes `corner_radius: CornerRadius`, `stroke: Stroke`, `stroke_kind: StrokeKind`, `round_to_pixels: Option<bool>`, and **`blur_width: f32`** (explicitly documented in `rect_shape.rs` as: *"This can be used to produce shadows and glow effects"*). That makes per-key RGB glow + rounded keycaps + hover/selection outlines trivial to draw without writing custom shaders.
- Drag-painting across multiple keys and marquee multi-selection are dead-simple: read `response.interact_pointer_pos()` while `response.dragged()` and hit-test against the 69 key rectangles directly in Rust.
- **Typography (2026 update)**: `epaint 0.38.1` now uses `harfrust 0.15` + `skrifa` + `vello_cpu 0.4` for glyph shaping and rasterization, and `eframe` enables `system_fonts` via `fontique 0.13` with `fontconfig-dlopen` — yielding much crisper text and proper system font fallback than older `egui` releases.

#### 4.2 Linux Wayland, HiDPI, fractional scaling & system dependencies
- Uses `winit 0.30.13` with `wayland`, `x11`, `smithay-clipboard`, and `accesskit_winit 0.34.2` enabled by default in `eframe`.
- **Renderer & software fallback caveat**: `eframe 0.38.1` defaults to `wgpu 30` (Vulkan/GLES) with an optional `glow` (OpenGL via `glutin`) backend (`crates/eframe/Cargo.toml`). **`eframe` has no built-in CPU software rasterizer** — on systems without working hardware Vulkan/OpenGL drivers, it depends on Mesa software drivers (`lavapipe` / `llvmpipe`).
- **System dependencies**: Very lean. `eframe/README.md` lists `libxcb-render0-dev`, `libxcb-shape0-dev`, `libxcb-xfixes0-dev`, `libxkbcommon-dev` (plus `libssl-dev` if TLS features are used); notably `fontique` enables `fontconfig-dlopen` (*"Load libfontconfig at runtime, so builds don't need its headers"*). Very clean for Arch/AUR and portable Linux packaging.
- **HiDPI / fractional scaling**: Works cleanly via `winit` `scale_factor` mapped to `pixels_per_point`, plus built-in `Ctrl+/-` UI zoom support.

#### 4.3 Custom design fidelity
- **Primary weakness for a Stitch-aligned consumer app**:
  - `egui`'s single-pass immediate-mode layout engine excels at developer tools, inspectors, and CAD/audio utilities, **not** pixel-faithful recreation of modern Figma/Stitch designs.
  - Because `egui` lays out widgets sequentially in one pass without a Flexbox/CSS-Grid constraint solver (unless adding third-party `egui_taffy`), exact proportional card grids, vertical centering, responsive multi-column cards, and rich hover/focus micro-interactions require manual rect math or multi-frame layout hacks.
  - `egui`'s default widget aesthetics (`Visuals`, `Style`) look distinctly "debug/tool UI"; customizing sliders, toggles, dropdowns, and cards to faithfully match a polished Stitch visual design often requires re-implementing custom widgets via `Painter`.
- **Bright spots**:
  - **Built-in color picker**: `crates/egui/src/widgets/color_picker.rs` ships a full HSV/RGB/Hex color picker out of the box (the only candidate besides GTK's modal `ColorDialog` with an inline color picker built in).
  - Simple state animations via `ctx.animate_value_with_time` / `ctx.animate_bool`, and continuous repainting for live RGB preview via `ctx.request_repaint()`.

#### 4.4 Licensing, open-source friendliness & ecosystem health
- **License**: **`MIT OR Apache-2.0`** — ideal permissive open-source licensing.
- **Ecosystem health**: Largest adoption in Rust GUI (~32.9k GitHub stars, ~13.7M recent `egui` downloads / ~11.2M `eframe` downloads on `crates.io`), very rapid release cadence (`0.36` → `0.37` → `0.38.1` across Aug–Dec 2026), and built-in headless testing (`egui_kittest`).
- **Caveat**: Frequent minor version bumps (`0.x`) bring periodic API tweaks and an aggressive MSRV (`rust-version = "1.95"` in `0.38.1`).

---

### 5. `gpui` (`zed-industries/gpui`)

- **Primary sources**:
  - Repository: [`zed-industries/gpui`](https://github.com/zed-industries/gpui) (`Apache-2.0`, pushed `2026-12-20`)
  - Latest published crates: [`gpui 0.3.0`](https://crates.io/crates/gpui) and [`gpui_platform 0.3.0`](https://crates.io/crates/gpui_platform) (`2026-12-09`)
  - Manifests, docs & source inspected: [`README.md`](https://github.com/zed-industries/gpui/blob/main/README.md), root [`Cargo.toml`](https://github.com/zed-industries/gpui/blob/main/Cargo.toml), [`crates/gpui/Cargo.toml`](https://github.com/zed-industries/gpui/blob/main/crates/gpui/Cargo.toml), [`crates/gpui_platform/Cargo.toml`](https://github.com/zed-industries/gpui/blob/main/crates/gpui_platform/Cargo.toml), [`crates/gpui_platform_linux/Cargo.toml`](https://github.com/zed-industries/gpui/blob/main/crates/gpui_platform_linux/Cargo.toml), [`crates/gpui_renderer_wgpu/Cargo.toml`](https://github.com/zed-industries/gpui/blob/main/crates/gpui_renderer_wgpu/Cargo.toml), [`crates/gpui/src/elements/canvas.rs`](https://github.com/zed-industries/gpui/blob/main/crates/gpui/src/elements/canvas.rs), [`crates/gpui/src/style.rs`](https://github.com/zed-industries/gpui/blob/main/crates/gpui/src/style.rs), [`crates/gpui_platform_linux/src/linux/wayland/window.rs`](https://github.com/zed-industries/gpui/blob/main/crates/gpui_platform_linux/src/linux/wayland/window.rs), [`docs/src/installation.md`](https://github.com/zed-industries/gpui/blob/main/docs/src/installation.md), [`docs/src/platforms/linux.md`](https://github.com/zed-industries/gpui/blob/main/docs/src/platforms/linux.md)
  - Companion widget ecosystem checked: [`longbridge/gpui-kit`](https://github.com/longbridge/gpui-kit) (`gpui-component 1.0.0`, `Apache-2.0`, ~23.6k stars)

#### 5.1 Custom interactive 2D canvas
- GPUI offers **both** a Tailwind-like Flexbox/Grid retained-styled element model (`div()` powered by `taffy 0.16` with flexbox + CSS Grid) **and** a low-level `gpui::canvas(prepaint, paint)` element (`crates/gpui/src/elements/canvas.rs`).
- For the 69-key ABNT2 keyboard, either approach shines:
  - Styled `div()` keycaps (positioned via Flexbox rows or CSS Grid/absolute coords) get GPU-accelerated **`BoxShadow { color, offset, blur_radius, spread_radius, inset }`** (`crates/gpui/src/style.rs` — supporting both outer RGB glow and subtle inset keycap bevels!), rounded borders, `.hover(...)`, `.on_mouse_down(...)`, `.on_mouse_move(...)` for drag-painting, and crisp `cosmic-text` + `swash` typography.
  - Or `gpui::canvas` directly invokes `Window::paint_shadows`, `Window::paint_quad`, `Window::paint_path` (`lyon_path` + `tiny-skia-path`), and `Window::paint_svg` at 120fps on the GPU.

#### 5.2 Linux Wayland, HiDPI, fractional scaling & system dependencies
- **Native Wayland backend**: Unlike `winit`-based toolkits, `gpui_platform_linux` implements its own direct Wayland client using `calloop`, `wayland-client`, `wayland-backend` (`client_system` + `dlopen`), `wayland-protocols` (`wp_fractional_scale_v1` + `wp_viewport` directly verified in `crates/gpui_platform_linux/src/linux/wayland/window.rs`), `xkbcommon`, and `ashpd` (xdg-desktop-portal for file dialogs).
  - **Note from `docs/src/platforms/linux.md`**: If both `wayland` and `x11` are enabled, GPUI selects Wayland when `WAYLAND_DISPLAY` is set and X11 when `DISPLAY` is set, and does **not** automatically fall back from one to the other if the chosen display is unreachable.
- **Renderer & software fallback**: `gpui_renderer_wgpu` renders via `wgpu 31.0.1` (`vulkan` and `gles` on Linux). There is **no built-in CPU software rasterizer** (software rendering relies on a `wgpu::DeviceType::Cpu` adapter such as Mesa `lavapipe`/`llvmpipe`; `wgpu_renderer.rs` explicitly checks `adapter_info.device_type == wgpu::DeviceType::Cpu`).
- **System dependencies**: Per `docs/src/platforms/linux.md`, Arch Linux requires:
  `fontconfig`, `wayland`, `libxkbcommon`, `libxcb`, `libxkbcommon-x11`, `vulkan-icd-loader` (plus GPU driver; optional `xdg-desktop-portal` for native file dialogs). Note also `crates/gpui_platform_linux/Cargo.toml` pulls `oo7` (secret service) and `notify-rust` unconditionally, and `README.md` documents optional `[patch.crates-io]` patches for `zed-industries/calloop` (idle callback starvation fix) and `zed-industries/khronos-egl` (driver error panic fix) on Linux.

#### 5.3 Custom design fidelity
- **Exceptional for Stitch/web-inspired visual designs**: GPUI's layout engine (`taffy` Flexbox + CSS Grid) and Tailwind-inspired fluent Rust API (`.flex()`, `.gap_3()`, `.rounded_xl()`, `.bg(...)`, `.border_1()`, `.shadow(...)`, `.hover(...)`, `AnimationExt`) let you translate a Google Stitch design almost directly into idiomatic Rust without fighting any platform theme or learning a separate DSL.
- **Major caveat — no built-in high-level widgets in `gpui` core**: `crates/gpui/src/elements/` only contains low-level primitives (`div`, `canvas`, `text`, `svg`, `img`, `list`, `uniform_list`, `anchored`, `deferred`, `animation`, `surface`). Sliders, dropdowns, toggles, tabs, text inputs, and color pickers must either be built from scratch or pulled from a third-party component library such as **`gpui-component`** ([`longbridge/gpui-kit`](https://github.com/longbridge/gpui-kit), `1.0.0`, `Apache-2.0`, 60+ shadcn-style desktop components). Note that `gpui-component` tracks specific GPUI versions (`gpui-pre` / `gpui-fast` features), which introduces third-party version coupling.

#### 5.4 Licensing, open-source friendliness & ecosystem health
- **License**: **`Apache-2.0`** (`zed-industries/gpui/LICENSE-APACHE`), completely decoupled from Zed's GPLv3 editor license. Permissive and open-source friendly.
- **Ecosystem health & churn risk**: Actively developed every day (pushed `2026-12-20`, ~8.1k stars on the standalone repo, ~618K recent `crates.io` downloads), proven in production by Zed and Delta.
- **Pre-1.0 risk**: `README.md` explicitly warns: *"GPUI is pre-1.0 and evolves actively alongside Zed and Delta, so releases can include breaking API changes"* and *"makes no guarantees about a minimum supported Rust version (MSRV) and tracks the latest stable release."* Also note `Cargo.toml` pulls git-pinned Zed forks (`zed-font-kit`, `zed-xim`) published as `-zed` crates, and compiles a sizable dependency graph.

---

## Trade-Off Synthesis for Ticket `#7` ("Choose the native Rust GUI toolkit")

Once the Google Stitch design artifacts are in the repository, ticket `#7` can weigh these concrete trade-offs against the actual screens:

1. **If you want the cleanest pure-Rust + MIT balance of custom design fidelity, built-in widgets, Wayland + CPU fallback, and maintainable Elm architecture → `iced` (`0.14.0`).**
   - *Strengths*: Pure `MIT`, minimal Linux `dlopen` deps, automatic `wgpu` → CPU fallback (`tiny-skia` in `0.14.0`, `vello-cpu` in `0.15.0`), built-in `Animation` API, reactive rendering, Elm state model that fits USB HID async commands cleanly, zero OS theme fighting.
   - *Costs to verify in `#7`*: You must build (or adopt) a custom color picker, and for per-key RGB glow you should plan either a custom `Widget` emitting `Quad`s with `Shadow { blur_radius }` (instead of pure `canvas::Frame`, which lacks blur/radial gradients in `0.14.0`) or a `wgpu` `Shader`.
2. **If you want pixel-for-pixel Stitch/CSS fidelity (Flexbox + Grid + `BoxShadow` blur/spread + Tailwind ergonomics) and don't mind pre-1.0 churn + GPU requirement → `gpui` (`0.3.0`, optionally with `gpui-component`).**
   - *Strengths*: Standalone `Apache-2.0` on `crates.io`, native Wayland `wp_fractional_scale_v1` + `wp_viewport`, `wgpu 31` GPU rendering at 120fps, best-in-class Flexbox/Grid + `BoxShadow` (inset + outset RGB glow) for translating Stitch layouts directly into Rust.
   - *Costs to verify in `#7`*: Pre-1.0 breaking churn + no MSRV guarantee, no high-level widgets in core (must build sliders/color-picker/inputs or depend on `gpui-component`), no built-in CPU software fallback (relies on Vulkan/GLES or Mesa `lavapipe`), and Linux `calloop`/`khronos-egl` patch caveats.
3. **If you want `1.x` stability, declarative Stitch-like markup + animations, and native drop-shadow RGB glow on both GPU and CPU → `slint` (`1.19.1`).**
   - *Strengths*: Only `1.x` semver-stable toolkit, `Rectangle` `drop-shadow-blur`/`drop-shadow-color` works in both FemtoVG and the built-in pure-Rust software renderer, declarative `animate` transitions, `live-preview` iteration, minimal Linux deps (`winit` + `femtovg`/`software`).
   - *Costs to verify in `#7`*: **Licensing decision** (GPLv3 for combined binary OR Royalty-free 2.0 with mandatory `AboutSlint` modal/splash + webpage badge), `.slint` DSL ↔ Rust bridge boilerplate, no built-in color picker, and `accesskit_winit` currently disabled on its `winit 0.31.0-beta.5` backend.
4. **If you prioritize rock-solid Linux Wayland/HiDPI/IME/accessibility and native Arch integration over static distro-agnostic binaries → `gtk4-rs` (`0.11.5`) + `relm4` (`0.11.0`).**
   - *Strengths*: Most battle-tested Wayland + fractional scaling + Vulkan/NGL/Cairo GSK stack on Linux, `MIT`/`Apache-2.0` bindings (`LGPL-2.1+` system libs), CSS `box-shadow`/`transition` + GPU `GtkSnapshot` or Cairo `DrawingArea`.
   - *Costs to verify in `#7`*: Dynamic C GTK4 dependency + distro version coupling (pushes portable distribution toward Flatpak), GObject subclassing complexity for GPU custom canvas, and extra CSS reset work to prevent user GTK themes from clashing with the custom Stitch design.
5. **If you prioritize fastest custom-canvas prototyping + built-in color picker and can tolerate looser Stitch visual fidelity → `egui` / `eframe` (`0.38.1`).**
   - *Strengths*: `MIT OR Apache-2.0`, fastest to prototype the 69-key ABNT2 interactive canvas (`Painter` + `RectShape::blur_width`), **only candidate with a built-in inline HSV/RGB color picker**, modern `harfrust`/`fontique` (`fontconfig-dlopen`) text stack, minimal Linux deps.
   - *Costs to verify in `#7`*: Immediate-mode single-pass layout fights bespoke Stitch card layouts and micro-animations, no built-in CPU software fallback (needs GPU or Mesa `llvmpipe`/`lavapipe`), and aggressive MSRV (`1.95`).

---

## Primary Sources Index

All sources verified `2026-12-20`:

- **`iced`**:
  - Repo & `0.14.0` release: <https://github.com/iced-rs/iced>, <https://github.com/iced-rs/iced/releases/tag/0.14.0> (`2025-12-07`)
  - Manifests & code: <https://github.com/iced-rs/iced/blob/0.14.0/Cargo.toml>, <https://github.com/iced-rs/iced/blob/master/Cargo.toml>, <https://github.com/iced-rs/iced/blob/0.14.0/winit/Cargo.toml>, <https://github.com/iced-rs/iced/blob/0.14.0/renderer/Cargo.toml>, <https://github.com/iced-rs/iced/blob/0.14.0/widget/src/canvas.rs>, <https://github.com/iced-rs/iced/blob/0.14.0/widget/src/canvas/program.rs>, <https://github.com/iced-rs/iced/blob/0.14.0/core/src/gradient.rs>, <https://github.com/iced-rs/iced/blob/0.14.0/core/src/shadow.rs>, <https://github.com/iced-rs/iced/blob/0.14.0/core/src/animation.rs>, <https://github.com/iced-rs/iced/blob/master/DEPENDENCIES.md>
  - Crates.io: <https://crates.io/crates/iced>
- **`gtk4-rs` / `relm4`**:
  - Repos & releases: <https://github.com/gtk-rs/gtk4-rs>, <https://github.com/gtk-rs/gtk4-rs/releases/tag/0.11.5> (`2026-09-20`), <https://github.com/Relm4/Relm4>, <https://github.com/Relm4/Relm4/tree/v0.11.0> (`2026-04-08`)
  - Manifests: <https://github.com/gtk-rs/gtk4-rs/blob/main/gtk4/Cargo.toml>, <https://github.com/Relm4/Relm4/blob/main/Cargo.toml>
  - Official GTK4 docs (Wayland fractional scale, GSK Vulkan/Cairo, CSS): <https://docs.gtk.org/gtk4/>, <https://docs.gtk.org/gsk4/>, <https://docs.gtk.org/gdk4-wayland/>
  - Crates.io: <https://crates.io/crates/gtk4>, <https://crates.io/crates/relm4>
- **`slint`**:
  - Repo & release: <https://github.com/slint-ui/slint>, <https://github.com/slint-ui/slint/releases/tag/v1.19.1> (`2026-11-24`)
  - Licensing & FAQ: <https://github.com/slint-ui/slint/blob/master/LICENSE.md>, <https://github.com/slint-ui/slint/blob/master/FAQ.md>
  - Manifests & renderers: <https://github.com/slint-ui/slint/blob/master/api/rs/slint/Cargo.toml>, <https://github.com/slint-ui/slint/blob/master/internal/backends/winit/Cargo.toml>, <https://github.com/slint-ui/slint/blob/master/internal/backends/selector/lib.rs>, <https://github.com/slint-ui/slint/blob/master/internal/renderers/femtovg/lib.rs>, <https://github.com/slint-ui/slint/blob/master/internal/renderers/software/lib.rs>, <https://github.com/slint-ui/slint/blob/master/docs/building.md>
  - Official docs: <https://docs.slint.dev/>
  - Crates.io: <https://crates.io/crates/slint>
- **`egui` / `eframe`**:
  - Repo & release: <https://github.com/emilk/egui>, <https://github.com/emilk/egui/releases/tag/0.38.1> (`2026-12-15`)
  - Manifests & source: <https://github.com/emilk/egui/blob/main/Cargo.toml>, <https://github.com/emilk/egui/blob/main/crates/eframe/Cargo.toml>, <https://github.com/emilk/egui/blob/main/crates/eframe/README.md>, <https://github.com/emilk/egui/blob/main/crates/epaint/Cargo.toml>, <https://github.com/emilk/egui/blob/main/crates/epaint/src/shapes/rect_shape.rs>, <https://github.com/emilk/egui/tree/main/crates/egui/src/widgets>
  - Crates.io: <https://crates.io/crates/egui>, <https://crates.io/crates/eframe>
- **`gpui` (+ `gpui_platform`, `gpui-component`)**:
  - Standalone repo & license: <https://github.com/zed-industries/gpui>, <https://github.com/zed-industries/gpui/blob/main/LICENSE-APACHE>, <https://github.com/zed-industries/gpui/blob/main/README.md>
  - Manifests & source: <https://github.com/zed-industries/gpui/blob/main/Cargo.toml>, <https://github.com/zed-industries/gpui/blob/main/crates/gpui/Cargo.toml>, <https://github.com/zed-industries/gpui/blob/main/crates/gpui_platform/Cargo.toml>, <https://github.com/zed-industries/gpui/blob/main/crates/gpui_platform_linux/Cargo.toml>, <https://github.com/zed-industries/gpui/blob/main/crates/gpui_renderer_wgpu/Cargo.toml>, <https://github.com/zed-industries/gpui/blob/main/crates/gpui/src/elements/canvas.rs>, <https://github.com/zed-industries/gpui/blob/main/crates/gpui/src/style.rs>, <https://github.com/zed-industries/gpui/blob/main/crates/gpui_platform_linux/src/linux/wayland/window.rs>
  - Official Linux docs: <https://github.com/zed-industries/gpui/blob/main/docs/src/installation.md>, <https://github.com/zed-industries/gpui/blob/main/docs/src/platforms/linux.md>, <https://gpui.rs/docs/>
  - Companion widgets: <https://github.com/longbridge/gpui-kit>, <https://github.com/longbridge/gpui-kit/blob/main/crates/component/Cargo.toml>
  - Crates.io: <https://crates.io/crates/gpui>, <https://crates.io/crates/gpui_platform>
