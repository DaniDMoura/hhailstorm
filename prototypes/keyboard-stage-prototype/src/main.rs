//! THROWAWAY PROTOTYPE for GitHub Issue #10:
//! "Three structurally distinct visual/badge variants of the interactive 69-key ABNT2
//! Husky Hailstorm photo-overlay stage in iced 0.14.0, switchable via bottom bar or ← / →."
//!
//! Validates:
//! 1. Normalized (0.0–1.0) hitbox alignment across all 69 Physical Keys + L-shaped ISO Enter (3,14)
//! 2. `wgpu` WGSL blend-mode RGB glow (`stage.wgsl`) + automatic `tiny-skia` CPU software fallback
//! 3. Hover, single-key selection, Shift+click multi-selection, and left/right drag-painting
//! 4. Semi-opaque obsidian override pill badges (`rgba(8,8,10,0.88)` + `#35363F`) & locked Fn keys
//!
//! Run (GPU / wgpu):      cargo run --manifest-path prototypes/keyboard-stage-prototype/Cargo.toml
//! Run (CPU / tiny-skia): ICED_BACKEND=tiny-skia cargo run --manifest-path prototypes/keyboard-stage-prototype/Cargo.toml

mod layout;
mod shader;
mod stage_canvas;

use std::collections::BTreeSet;
use std::path::Path;

use iced::border::Radius;
use iced::keyboard::{self, Key, key::Named};
use iced::widget::{
    button, column, container, row, rule, shader as shader_widget, slider, space, stack, text,
    toggler, Canvas,
};
use iced::{Alignment, Background, Border, Color, Element, Fill, Font, Length, Padding, Size, Subscription, Theme};

use crate::layout::{KEYS, KEY_COUNT, find_by_matrix, zone_arrows, zone_modifiers, zone_numbers, zone_wasd};
use crate::shader::StageShaderProgram;
use crate::stage_canvas::{StageCanvas, StageEvent};

// `hailstorm-antigravity` Stitch design tokens
const AG_SHELL: Color = Color::from_rgb(0x13 as f32 / 255.0, 0x13 as f32 / 255.0, 0x15 as f32 / 255.0);
const AG_PANEL: Color = Color::from_rgb(0x08 as f32 / 255.0, 0x08 as f32 / 255.0, 0x0A as f32 / 255.0);
const AG_SURFACE: Color = Color::from_rgb(0x14 as f32 / 255.0, 0x14 as f32 / 255.0, 0x17 as f32 / 255.0);
const AG_ELEVATED: Color = Color::from_rgb(0x1B as f32 / 255.0, 0x1C as f32 / 255.0, 0x21 as f32 / 255.0);
const AG_HOVER: Color = Color::from_rgb(0x22 as f32 / 255.0, 0x23 as f32 / 255.0, 0x29 as f32 / 255.0);
const AG_BORDER: Color = Color::from_rgb(0x26 as f32 / 255.0, 0x27 as f32 / 255.0, 0x2D as f32 / 255.0);
const AG_BORDER_STRONG: Color = Color::from_rgb(0x35 as f32 / 255.0, 0x36 as f32 / 255.0, 0x3F as f32 / 255.0);
const AG_TEXT: Color = Color::from_rgb(0xF2 as f32 / 255.0, 0xF2 as f32 / 255.0, 0xF4 as f32 / 255.0);
const AG_MUTED: Color = Color::from_rgb(0x8A as f32 / 255.0, 0x8C as f32 / 255.0, 0x94 as f32 / 255.0);
const AG_EMERALD: Color = Color::from_rgb(0x34 as f32 / 255.0, 0xD3 as f32 / 255.0, 0x99 as f32 / 255.0);
const AG_AMBER: Color = Color::from_rgb(0xFB as f32 / 255.0, 0xBF as f32 / 255.0, 0x24 as f32 / 255.0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageVariant {
    A,
    B,
    C,
}

impl StageVariant {
    fn id(self) -> u8 {
        match self {
            Self::A => 0,
            Self::B => 1,
            Self::C => 2,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::A => "A (Studio Underglow + Compact Pill)",
            Self::B => "B (Vivid Skirt Halo + Corner Tag)",
            Self::C => "C (Pudding Color Wash + Full Card)",
        }
    }

    fn next(self) -> Self {
        match self {
            Self::A => Self::B,
            Self::B => Self::C,
            Self::C => Self::A,
        }
    }

    fn prev(self) -> Self {
        match self {
            Self::A => Self::C,
            Self::B => Self::A,
            Self::C => Self::B,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageMode {
    PerKeyRgb,
    BaseLayer,
    FnLayer,
}

impl StageMode {
    fn title(self) -> &'static str {
        match self {
            Self::PerKeyRgb => "RGB per-key",
            Self::BaseLayer => "Camada Base",
            Self::FnLayer => "Camada Fn",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeKind {
    Standard,
    Combo,
    Media,
    Macro,
    FnKey,
    Disabled,
}

#[derive(Debug, Clone)]
pub struct KeyBadge {
    pub short_label: String,
    pub detail: String,
    pub kind: BadgeKind,
}

#[derive(Debug, Clone, Copy)]
pub enum QuickZone {
    Wasd,
    Arrows,
    Numbers,
    Modifiers,
    RainbowWave,
    ApplyAll,
    ClearAll,
}

#[derive(Debug, Clone)]
enum Message {
    Stage(StageEvent),
    PrevVariant,
    NextVariant,
    SetMode(StageMode),
    SelectBrush(Option<Color>),
    SetBrightness(f32),
    ApplyZone(QuickZone),
    ToggleWireframe(bool),
    ToggleBadgesAlways(bool),
    ToggleCpuFallback(bool),
    AssignSampleBadge(Option<(&'static str, &'static str, BadgeKind)>),
    ClearSelection,
}

struct PrototypeApp {
    photo_handle: iced::widget::image::Handle,
    variant: StageVariant,
    mode: StageMode,
    colors: [Option<Color>; KEY_COUNT],
    base_badges: [Option<KeyBadge>; KEY_COUNT],
    fn_badges: [Option<KeyBadge>; KEY_COUNT],
    brush: Option<Color>,
    brightness: f32,
    hovered: Option<usize>,
    hovered_norm: Option<(f32, f32)>,
    selected: BTreeSet<usize>,
    dragging_active: bool,
    show_wireframe: bool,
    show_badges_always: bool,
    force_cpu_fallback: bool,
    env_is_tiny_skia: bool,
    stage_size: Size,
    last_action: String,
}

const SWATCHES: &[(&str, Option<Color>)] = &[
    ("Ciano", Some(Color::from_rgb(0.05, 0.85, 1.0))),
    ("Magenta", Some(Color::from_rgb(0.95, 0.22, 0.78))),
    ("Âmbar", Some(Color::from_rgb(1.0, 0.68, 0.10))),
    ("Esmeralda", Some(Color::from_rgb(0.15, 0.90, 0.55))),
    ("Coral", Some(Color::from_rgb(1.0, 0.28, 0.28))),
    ("Violeta", Some(Color::from_rgb(0.56, 0.36, 1.0))),
    ("Branco", Some(Color::from_rgb(0.96, 0.97, 1.0))),
    ("Apagar", None),
];

impl PrototypeApp {
    fn boot() -> Self {
        let photo_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/husky-hailstorm.png");
        let photo_handle = iced::widget::image::Handle::from_path(photo_path);

        let env_is_tiny_skia = std::env::var("ICED_BACKEND")
            .map(|v| v.to_ascii_lowercase().contains("tiny-skia"))
            .unwrap_or(false);

        let mut colors = [None; KEY_COUNT];
        // Pre-populate a visually rich initial Per-Key Map so glow + ISO Enter are immediately testable!
        for idx in zone_wasd() {
            colors[idx] = Some(Color::from_rgb(0.05, 0.85, 1.0)); // Cyan WASD
        }
        for idx in zone_arrows() {
            colors[idx] = Some(Color::from_rgb(1.0, 0.68, 0.10)); // Amber arrows
        }
        if let Some(esc) = find_by_matrix(1, 0) {
            colors[esc] = Some(Color::from_rgb(1.0, 0.28, 0.28)); // Red Esc
        }
        if let Some(enter) = find_by_matrix(3, 14) {
            colors[enter] = Some(Color::from_rgb(0.95, 0.22, 0.78)); // Magenta ISO Enter!
        }
        if let Some(space) = find_by_matrix(5, 6) {
            colors[space] = Some(Color::from_rgb(0.56, 0.36, 1.0)); // Violet Space
        }
        for (r, c) in [(1, 16), (2, 16), (3, 16), (4, 16)] {
            if let Some(idx) = find_by_matrix(r, c) {
                colors[idx] = Some(Color::from_rgb(0.15, 0.90, 0.55)); // Emerald nav col
            }
        }

        // Realistic Base Layer overrides
        let mut base_badges: [Option<KeyBadge>; KEY_COUNT] = std::array::from_fn(|_| None);
        set_badge(&mut base_badges, 3, 0, "FN", "CapsLk → Fn", BadgeKind::FnKey);
        set_badge(&mut base_badges, 1, 16, "M1", "Macro: Deploy", BadgeKind::Macro);
        set_badge(&mut base_badges, 2, 16, "PLAY", "Mídia: Play/Pause", BadgeKind::Media);
        set_badge(&mut base_badges, 3, 16, "C+C", "Combo: Ctrl+C", BadgeKind::Combo);
        set_badge(&mut base_badges, 4, 16, "OFF", "Tecla Desativada", BadgeKind::Disabled);
        set_badge(&mut base_badges, 3, 14, "RET", "Enter → F13 (teste ISO)", BadgeKind::Standard);

        // Realistic FN Layer custom bindings (strictly on non-firmware-reserved keys!)
        let mut fn_badges: [Option<KeyBadge>; KEY_COUNT] = std::array::from_fn(|_| None);
        set_badge(&mut fn_badges, 2, 2, "PLAY", "Fn+W → Play/Pause", BadgeKind::Media);
        set_badge(&mut fn_badges, 3, 10, "WHL↑", "Fn+L → Mouse Wheel Up", BadgeKind::Media);
        set_badge(&mut fn_badges, 4, 2, "M2", "Fn+Z → Macro: Git Sync", BadgeKind::Macro);
        set_badge(&mut fn_badges, 4, 3, "F16", "Fn+X → F16", BadgeKind::Standard);
        set_badge(&mut fn_badges, 3, 14, "M3", "Fn+Enter → Macro: Build", BadgeKind::Macro);

        let mut selected = BTreeSet::new();
        if let Some(enter) = find_by_matrix(3, 14) {
            selected.insert(enter);
        }

        Self {
            photo_handle,
            variant: StageVariant::A,
            mode: StageMode::PerKeyRgb,
            colors,
            base_badges,
            fn_badges,
            brush: Some(Color::from_rgb(0.05, 0.85, 1.0)),
            brightness: 0.90,
            hovered: None,
            hovered_norm: None,
            selected,
            dragging_active: false,
            show_wireframe: false,
            show_badges_always: true,
            force_cpu_fallback: false,
            env_is_tiny_skia,
            stage_size: Size::ZERO,
            last_action: "Pronto — clique/arraste para pintar ou alterne variantes (←/→)".into(),
        }
    }

    fn active_badges(&self) -> &[Option<KeyBadge>; KEY_COUNT] {
        match self.mode {
            StageMode::FnLayer => &self.fn_badges,
            StageMode::BaseLayer | StageMode::PerKeyRgb => &self.base_badges,
        }
    }

    fn active_badges_mut(&mut self) -> &mut [Option<KeyBadge>; KEY_COUNT] {
        match self.mode {
            StageMode::FnLayer => &mut self.fn_badges,
            StageMode::BaseLayer | StageMode::PerKeyRgb => &mut self.base_badges,
        }
    }

    fn update(&mut self, msg: Message) {
        match msg {
            Message::Stage(ev) => match ev {
                StageEvent::HoverChanged(h, norm) => {
                    self.hovered = h;
                    self.hovered_norm = norm;
                }
                StageEvent::KeyClicked {
                    index,
                    shift,
                    right_button,
                } => {
                    let key = &KEYS[index];
                    match self.mode {
                        StageMode::PerKeyRgb => {
                            if right_button {
                                self.colors[index] = None;
                                self.dragging_active = true;
                                self.last_action = format!("Apagou {} ({},{})", key.label, key.row, key.col);
                            } else {
                                if shift {
                                    if !self.selected.remove(&index) {
                                        self.selected.insert(index);
                                    }
                                } else {
                                    self.selected.clear();
                                    self.selected.insert(index);
                                }
                                self.colors[index] = self.brush;
                                self.dragging_active = true;
                                self.last_action = format!("Pintou {} ({},{})", key.label, key.row, key.col);
                            }
                        }
                        StageMode::BaseLayer | StageMode::FnLayer => {
                            if shift {
                                if !self.selected.remove(&index) {
                                    self.selected.insert(index);
                                }
                            } else {
                                self.selected.clear();
                                self.selected.insert(index);
                            }
                            if right_button {
                                self.active_badges_mut()[index] = None;
                                self.last_action = format!("Removeu override em {}", key.label);
                            } else if self.mode == StageMode::FnLayer && key.factory_fn_reserved {
                                self.last_action = format!(
                                    "{} reservada pelo firmware na Camada Fn (ação de fábrica: {})",
                                    key.label, key.factory_fn_legend
                                );
                            } else {
                                self.last_action = format!("Selecionou {} ({},{}) pos={}", key.label, key.row, key.col, key.pos);
                            }
                        }
                    }
                }
                StageEvent::DragPaint { index, erase } => {
                    self.hovered = Some(index);
                    self.dragging_active = true;
                    let key = &KEYS[index];
                    if erase {
                        self.colors[index] = None;
                        self.last_action = format!("Arrastando (apagar): {}", key.label);
                    } else {
                        self.colors[index] = self.brush;
                        self.selected.insert(index);
                        self.last_action = format!("Arrastando (pintar): {}", key.label);
                    }
                }
                StageEvent::DragEnded => {
                    self.dragging_active = false;
                }
                StageEvent::StageBoundsChanged(sz) => {
                    self.stage_size = sz;
                }
            },
            Message::PrevVariant => {
                self.variant = self.variant.prev();
                self.last_action = format!("Variante → {}", self.variant.label());
            }
            Message::NextVariant => {
                self.variant = self.variant.next();
                self.last_action = format!("Variante → {}", self.variant.label());
            }
            Message::SetMode(m) => {
                self.mode = m;
                self.last_action = format!("Modo → {}", m.title());
            }
            Message::SelectBrush(c) => {
                self.brush = c;
                self.last_action = match c {
                    Some(col) => format!("Pincel → {}", color_hex(col)),
                    None => "Pincel → Apagar LED".into(),
                };
            }
            Message::SetBrightness(b) => {
                self.brightness = b;
            }
            Message::ApplyZone(z) => match z {
                QuickZone::Wasd => {
                    for i in zone_wasd() {
                        self.colors[i] = self.brush;
                    }
                    self.last_action = "Aplicou cor em WASD".into();
                }
                QuickZone::Arrows => {
                    for i in zone_arrows() {
                        self.colors[i] = self.brush;
                    }
                    self.last_action = "Aplicou cor em Setas".into();
                }
                QuickZone::Numbers => {
                    for i in zone_numbers() {
                        self.colors[i] = self.brush;
                    }
                    self.last_action = "Aplicou cor em Números (1–=)".into();
                }
                QuickZone::Modifiers => {
                    for i in zone_modifiers() {
                        self.colors[i] = self.brush;
                    }
                    self.last_action = "Aplicou cor em Modificadores".into();
                }
                QuickZone::RainbowWave => {
                    for k in KEYS.iter() {
                        let cx = k.bounding_rect().center().0;
                        let t = ((cx - 0.11) / 0.82).clamp(0.0, 1.0);
                        self.colors[k.index] = Some(hsv_to_rgb(t * 360.0, 0.88, 1.0));
                    }
                    self.last_action = "Aplicou arco-íris nas 69 teclas".into();
                }
                QuickZone::ApplyAll => {
                    for slot in self.colors.iter_mut() {
                        *slot = self.brush;
                    }
                    self.last_action = "Aplicou cor em todas as 69 teclas".into();
                }
                QuickZone::ClearAll => {
                    self.colors = [None; KEY_COUNT];
                    self.last_action = "Limpou todos os LEDs".into();
                }
            },
            Message::ToggleWireframe(v) => {
                self.show_wireframe = v;
                self.last_action = if v {
                    "Wireframe 69 hitboxes ATIVO".into()
                } else {
                    "Wireframe 69 hitboxes oculto".into()
                };
            }
            Message::ToggleBadgesAlways(v) => {
                self.show_badges_always = v;
            }
            Message::ToggleCpuFallback(v) => {
                self.force_cpu_fallback = v;
                self.last_action = if v {
                    "Preview Fallback CPU (tiny-skia) ATIVO".into()
                } else {
                    "Renderizador WGSL GPU ativo".into()
                };
            }
            Message::AssignSampleBadge(spec) => {
                let targets: Vec<usize> = self.selected.iter().copied().collect();
                let is_fn = self.mode == StageMode::FnLayer;
                let mut skipped = 0usize;
                for idx in targets {
                    if is_fn && KEYS[idx].factory_fn_reserved {
                        skipped += 1;
                        continue;
                    }
                    self.active_badges_mut()[idx] = spec.map(|(short, detail, kind)| KeyBadge {
                        short_label: short.to_string(),
                        detail: detail.to_string(),
                        kind,
                    });
                }
                self.last_action = if skipped > 0 {
                    format!("Ignorou {skipped} tecla(s) reservada(s) pelo firmware na Camada Fn")
                } else if let Some((s, _, _)) = spec {
                    format!("Atribuiu badge [{s}] à seleção")
                } else {
                    "Restaurou seleção para padrão de fábrica".into()
                };
            }
            Message::ClearSelection => {
                self.selected.clear();
                self.last_action = "Seleção limpa".into();
            }
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        keyboard::listen().filter_map(|event| match event {
            keyboard::Event::KeyPressed { key, .. } => match key {
                Key::Named(Named::ArrowLeft) => Some(Message::PrevVariant),
                Key::Named(Named::ArrowRight) => Some(Message::NextVariant),
                Key::Named(Named::Escape) => Some(Message::ClearSelection),
                _ => None,
            },
            _ => None,
        })
    }

    fn view(&self) -> Element<'_, Message> {
        let lit_count = self.colors.iter().filter(|c| c.is_some()).count();
        let badge_count = self.active_badges().iter().filter(|b| b.is_some()).count();
        let backend_label = if self.env_is_tiny_skia {
            "tiny-skia (real CPU)"
        } else if self.force_cpu_fallback {
            "CPU fallback preview"
        } else {
            "wgpu (WGSL blend)"
        };

        // Top stage bar
        let status_dot = container(text(""))
            .width(8)
            .height(8)
            .style(move |_| container::Style {
                background: Some(Background::Color(if self.env_is_tiny_skia || self.force_cpu_fallback {
                    AG_AMBER
                } else {
                    AG_EMERALD
                })),
                border: Border {
                    radius: Radius::from(999.0),
                    ..Default::default()
                },
                ..Default::default()
            });

        let top_left_pill = pill_box(
            row![
                status_dot,
                text(format!("PROTOTYPE · {backend_label}"))
                    .size(12)
                    .font(Font::MONOSPACE)
                    .color(AG_TEXT),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );

        let top_right_pill = pill_box(
            text(format!(
                "65% ABNT2 · 69 Teclas · {} · {}",
                self.mode.title(),
                self.variant.label()
            ))
            .size(12)
            .font(Font::MONOSPACE)
            .color(AG_MUTED),
        );

        let stage_header = row![top_left_pill, space::horizontal(), top_right_pill]
            .align_y(Alignment::Center)
            .width(Fill);

        // Interactive keyboard stage (WGSL shader underneath + interactive Canvas / CPU fallback on top)
        let canvas_layer: Element<'_, StageEvent> = Canvas::new(StageCanvas {
            photo_handle: &self.photo_handle,
            colors: &self.colors,
            brightness: self.brightness,
            variant: self.variant,
            mode: self.mode,
            hovered: self.hovered,
            selected: &self.selected,
            badges: self.active_badges(),
            show_wireframe: self.show_wireframe,
            show_badges_always: self.show_badges_always,
            force_cpu_fallback: self.force_cpu_fallback,
        })
        .width(Fill)
        .height(Fill)
        .into();
        let canvas_layer = canvas_layer.map(Message::Stage);

        let stage_surface: Element<'_, Message> = if !self.force_cpu_fallback && !self.env_is_tiny_skia {
            let shader_layer: Element<'_, Message> = shader_widget(StageShaderProgram {
                colors: self.colors,
                brightness: self.brightness,
                variant_id: self.variant.id(),
                hovered: self.hovered,
                selected: self.selected.iter().next().copied(),
            })
            .width(Fill)
            .height(Fill)
            .into();
            stack![shader_layer, canvas_layer].width(Fill).height(Fill).into()
        } else {
            canvas_layer
        };

        // 4-column Stitch telemetry strip (surfaces full live prototype state)
        let hover_value = match (self.hovered, self.hovered_norm) {
            (Some(idx), Some((nx, ny))) => {
                let k = &KEYS[idx];
                let shape = if k.is_iso_enter() { "L-Poly" } else { "Rect" };
                format!(
                    "{} ({},{}) p{} [{shape}] ({nx:.3},{ny:.3})",
                    k.label, k.row, k.col, k.pos
                )
            }
            (Some(idx), None) => {
                let k = &KEYS[idx];
                format!("{} ({},{}) pos={}", k.label, k.row, k.col, k.pos)
            }
            _ => "Passe o cursor sobre uma tecla".into(),
        };

        let sel_value = if self.selected.is_empty() {
            format!("Nenhuma · LEDs {lit_count}/69")
        } else if self.selected.len() == 1 {
            let k = &KEYS[*self.selected.iter().next().unwrap()];
            let drag = if self.dragging_active { " · PINTANDO" } else { "" };
            format!("{} ({},{}) · LEDs {lit_count}/69{drag}", k.label, k.row, k.col)
        } else {
            format!("{} teclas · LEDs {lit_count}/69", self.selected.len())
        };

        let viewport_value = format!(
            "{}×{} px · {}",
            self.stage_size.width.round() as u32,
            self.stage_size.height.round() as u32,
            backend_label
        );

        let telemetry_row = row![
            telemetry_card("Tecla Sob Cursor", hover_value),
            telemetry_card("Seleção & Per-Key Map", sel_value),
            telemetry_card("Stage & Renderizador", viewport_value),
            telemetry_card(
                "Última Ação",
                format!("{} (Badges: {badge_count})", self.last_action),
            ),
        ]
        .spacing(12)
        .width(Fill);

        // Floating bottom-center Variant Switcher (per prototype/UI.md)
        let variant_switcher = container(
            row![
                switcher_arrow_btn("←", Message::PrevVariant),
                text(format!("Variant {}", self.variant.label()))
                    .size(12)
                    .font(Font::MONOSPACE)
                    .color(AG_TEXT),
                switcher_arrow_btn("→", Message::NextVariant),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        )
        .padding([6, 12])
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgba8(20, 20, 23, 0.96))),
            border: Border {
                color: AG_BORDER_STRONG,
                width: 1.0,
                radius: Radius::from(999.0),
            },
            ..Default::default()
        });

        let stage_with_switcher = stack![
            stage_surface,
            container(variant_switcher)
                .width(Fill)
                .height(Fill)
                .align_x(Alignment::Center)
                .align_y(Alignment::End)
                .padding(Padding {
                    top: 0.0,
                    right: 0.0,
                    bottom: 8.0,
                    left: 0.0,
                }),
        ]
        .width(Fill)
        .height(Fill);

        let stage_column = column![stage_header, stage_with_switcher, telemetry_row]
            .spacing(16)
            .width(Fill)
            .height(Fill);

        // Right Stitch inspector rail (380px)
        let inspector = self.view_inspector();

        let obsidian_panel = container(
            row![stage_column, inspector]
                .spacing(20)
                .width(Fill)
                .height(Fill),
        )
        .padding(20)
        .width(Fill)
        .height(Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(AG_PANEL)),
            border: Border {
                color: AG_BORDER,
                width: 1.0,
                radius: Radius::from(16.0),
            },
            ..Default::default()
        });

        container(obsidian_panel)
            .padding(14)
            .width(Fill)
            .height(Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(AG_SHELL)),
                ..Default::default()
            })
            .into()
    }

    fn view_inspector(&self) -> Element<'_, Message> {
        let mode_tabs = row![
            mode_btn("RGB per-key", self.mode == StageMode::PerKeyRgb, StageMode::PerKeyRgb),
            mode_btn("Base", self.mode == StageMode::BaseLayer, StageMode::BaseLayer),
            mode_btn("Fn", self.mode == StageMode::FnLayer, StageMode::FnLayer),
        ]
        .spacing(6)
        .width(Fill);

        let mut content = column![
            row![
                text("Husky Hailstorm").size(15).color(AG_TEXT),
                space::horizontal(),
                text("PROTOTYPE #10").size(11).font(Font::MONOSPACE).color(AG_MUTED),
            ]
            .align_y(Alignment::Center),
            mode_tabs,
            rule::horizontal(1).style(|_| rule::Style {
                color: AG_HOVER,
                radius: Radius::from(0.0),
                fill_mode: rule::FillMode::Full,
                snap: true,
            }),
        ]
        .spacing(14);

        match self.mode {
            StageMode::PerKeyRgb => {
                // Brush swatches (2 rows of 4)
                let row1 = row(SWATCHES[0..4].iter().map(|&(name, col)| {
                    swatch_btn(name, col, self.brush == col)
                }))
                .spacing(6)
                .width(Fill);
                let row2 = row(SWATCHES[4..8].iter().map(|&(name, col)| {
                    swatch_btn(name, col, self.brush == col)
                }))
                .spacing(6)
                .width(Fill);

                let zones1 = row![
                    action_btn("WASD", Message::ApplyZone(QuickZone::Wasd)),
                    action_btn("Setas", Message::ApplyZone(QuickZone::Arrows)),
                    action_btn("1–=", Message::ApplyZone(QuickZone::Numbers)),
                ]
                .spacing(6)
                .width(Fill);
                let zones2 = row![
                    action_btn("Mods", Message::ApplyZone(QuickZone::Modifiers)),
                    action_btn("Arco-íris", Message::ApplyZone(QuickZone::RainbowWave)),
                    action_btn("Tudo", Message::ApplyZone(QuickZone::ApplyAll)),
                ]
                .spacing(6)
                .width(Fill);

                let bright_pct = (self.brightness * 100.0).round() as u32;
                let bright_row = column![
                    row![
                        text("Intensidade LED").size(12).color(AG_MUTED),
                        space::horizontal(),
                        text(format!("{bright_pct}%"))
                            .size(12)
                            .font(Font::MONOSPACE)
                            .color(AG_TEXT),
                    ],
                    slider(0.0..=1.0, self.brightness, Message::SetBrightness).step(0.05_f32),
                ]
                .spacing(6);

                content = content
                    .push(text("Cor do Pincel (clique/arraste no teclado; dir. apaga)").size(12).color(AG_MUTED))
                    .push(row1)
                    .push(row2)
                    .push(text("Zonas Rápidas").size(12).color(AG_MUTED))
                    .push(zones1)
                    .push(zones2)
                    .push(bright_row)
                    .push(action_btn("Limpar Todos os LEDs", Message::ApplyZone(QuickZone::ClearAll)));
            }
            StageMode::BaseLayer | StageMode::FnLayer => {
                let sel_desc = if let Some(&idx) = self.selected.iter().next() {
                    let k = &KEYS[idx];
                    let extra = if self.mode == StageMode::FnLayer && k.factory_fn_reserved {
                        format!(" · 🔒 Reservada FW ({})", k.factory_fn_legend)
                    } else if let Some(b) = &self.active_badges()[idx] {
                        format!(" → {}", b.detail)
                    } else {
                        " · Padrão de fábrica".into()
                    };
                    format!("{} ({},{}) pos={}{extra}", k.label, k.row, k.col, k.pos)
                } else {
                    "Selecione uma tecla no teclado".into()
                };

                let sel_box = container(text(sel_desc).size(12).font(Font::MONOSPACE).color(AG_TEXT))
                    .padding([10, 12])
                    .width(Fill)
                    .style(|_| container::Style {
                        background: Some(Background::Color(AG_PANEL)),
                        border: Border {
                            color: AG_BORDER,
                            width: 1.0,
                            radius: Radius::from(8.0),
                        },
                        ..Default::default()
                    });

                let assign_row1 = row![
                    action_btn(
                        "F13",
                        Message::AssignSampleBadge(Some(("F13", "Tecla Padrão: F13", BadgeKind::Standard)))
                    ),
                    action_btn(
                        "C+S+P",
                        Message::AssignSampleBadge(Some(("C+S+P", "Combo: Ctrl+Shift+P", BadgeKind::Combo)))
                    ),
                    action_btn(
                        "PLAY",
                        Message::AssignSampleBadge(Some(("PLAY", "Mídia: Play/Pause", BadgeKind::Media)))
                    ),
                ]
                .spacing(6)
                .width(Fill);

                let assign_row2 = row![
                    action_btn(
                        "M1",
                        Message::AssignSampleBadge(Some(("M1", "Macro Slot 0: Deploy", BadgeKind::Macro)))
                    ),
                    action_btn(
                        "FN",
                        Message::AssignSampleBadge(Some(("FN", "Ativador Fn", BadgeKind::FnKey)))
                    ),
                    action_btn(
                        "OFF",
                        Message::AssignSampleBadge(Some(("OFF", "Desativada", BadgeKind::Disabled)))
                    ),
                ]
                .spacing(6)
                .width(Fill);

                content = content
                    .push(text("Tecla Selecionada").size(12).color(AG_MUTED))
                    .push(sel_box)
                    .push(text("Aplicar Badge de Teste na Seleção").size(12).color(AG_MUTED))
                    .push(assign_row1)
                    .push(assign_row2)
                    .push(action_btn("Restaurar Seleção (Padrão)", Message::AssignSampleBadge(None)));

                if self.mode == StageMode::FnLayer {
                    content = content.push(
                        text("Teclas com · <ação> têm precedência de firmware na Camada Fn e ficam somente leitura.")
                            .size(11)
                            .color(AG_MUTED),
                    );
                }
            }
        }

        // Validation switches for all 4 criteria of Issue #10
        let validation_box = container(
            column![
                text("Validação do Protótipo (#10)").size(12).color(AG_TEXT),
                toggler(self.show_wireframe)
                    .label("Wireframe 69 hitboxes + ISO Enter")
                    .on_toggle(Message::ToggleWireframe)
                    .size(18)
                    .text_size(12),
                toggler(self.show_badges_always)
                    .label("Exibir badges também no modo RGB")
                    .on_toggle(Message::ToggleBadgesAlways)
                    .size(18)
                    .text_size(12),
                toggler(self.force_cpu_fallback || self.env_is_tiny_skia)
                    .label("Simular fallback CPU (tiny-skia)")
                    .on_toggle(Message::ToggleCpuFallback)
                    .size(18)
                    .text_size(12),
                text("Dica: ← / → alternam variantes A/B/C · Esc limpa seleção")
                    .size(11)
                    .font(Font::MONOSPACE)
                    .color(AG_MUTED),
            ]
            .spacing(10),
        )
        .padding(12)
        .width(Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(AG_PANEL)),
            border: Border {
                color: AG_BORDER,
                width: 1.0,
                radius: Radius::from(10.0),
            },
            ..Default::default()
        });

        content = content
            .push(space::vertical())
            .push(validation_box);

        container(content)
            .width(Length::Fixed(372.0))
            .height(Fill)
            .padding(18)
            .style(|_| container::Style {
                background: Some(Background::Color(AG_SURFACE)),
                border: Border {
                    color: AG_BORDER,
                    width: 1.0,
                    radius: Radius::from(14.0),
                },
                ..Default::default()
            })
            .into()
    }
}

fn set_badge(
    arr: &mut [Option<KeyBadge>; KEY_COUNT],
    row: u8,
    col: u8,
    short: &str,
    detail: &str,
    kind: BadgeKind,
) {
    if let Some(idx) = find_by_matrix(row, col) {
        arr[idx] = Some(KeyBadge {
            short_label: short.to_string(),
            detail: detail.to_string(),
            kind,
        });
    }
}

fn pill_box<'a>(inner: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(inner)
        .padding([6, 12])
        .style(|_| container::Style {
            background: Some(Background::Color(AG_SURFACE)),
            border: Border {
                color: AG_BORDER,
                width: 1.0,
                radius: Radius::from(999.0),
            },
            ..Default::default()
        })
        .into()
}

fn telemetry_card<'a>(label: &'a str, value: String) -> Element<'a, Message> {
    container(
        column![
            text(label).size(11).color(AG_MUTED),
            text(value).size(12).font(Font::MONOSPACE).color(AG_TEXT),
        ]
        .spacing(4),
    )
    .padding([10, 12])
    .width(Fill)
    .style(|_| container::Style {
        background: Some(Background::Color(AG_SURFACE)),
        border: Border {
            color: AG_BORDER,
            width: 1.0,
            radius: Radius::from(10.0),
        },
        ..Default::default()
    })
    .into()
}

fn mode_btn<'a>(label: &'a str, active: bool, mode: StageMode) -> Element<'a, Message> {
    button(
        text(label)
            .size(12)
            .color(if active { AG_PANEL } else { AG_TEXT })
            .center(),
    )
    .on_press(Message::SetMode(mode))
    .width(Fill)
    .padding([7, 8])
    .style(move |_, status| {
        let bg = if active {
            Color::WHITE
        } else if matches!(status, button::Status::Hovered) {
            AG_HOVER
        } else {
            AG_ELEVATED
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if active { AG_PANEL } else { AG_TEXT },
            border: Border {
                color: if active { Color::WHITE } else { AG_BORDER },
                width: 1.0,
                radius: Radius::from(7.0),
            },
            ..Default::default()
        }
    })
    .into()
}

fn swatch_btn<'a>(label: &'a str, color: Option<Color>, active: bool) -> Element<'a, Message> {
    let dot = container(text(""))
        .width(10)
        .height(10)
        .style(move |_| container::Style {
            background: Some(Background::Color(color.unwrap_or(AG_PANEL))),
            border: Border {
                color: if color.is_some() { Color::TRANSPARENT } else { AG_MUTED },
                width: if color.is_some() { 0.0 } else { 1.0 },
                radius: Radius::from(999.0),
            },
            ..Default::default()
        });

    button(
        row![dot, text(label).size(11).color(AG_TEXT)]
            .spacing(5)
            .align_y(Alignment::Center),
    )
    .on_press(Message::SelectBrush(color))
    .width(Fill)
    .padding([6, 7])
    .style(move |_, status| button::Style {
        background: Some(Background::Color(if active {
            AG_HOVER
        } else if matches!(status, button::Status::Hovered) {
            AG_ELEVATED
        } else {
            AG_PANEL
        })),
        text_color: AG_TEXT,
        border: Border {
            color: if active { Color::WHITE } else { AG_BORDER },
            width: if active { 1.2 } else { 1.0 },
            radius: Radius::from(7.0),
        },
        ..Default::default()
    })
    .into()
}

fn action_btn<'a>(label: &'a str, msg: Message) -> Element<'a, Message> {
    button(text(label).size(12).color(AG_TEXT).center())
        .on_press(msg)
        .width(Fill)
        .padding([7, 10])
        .style(|_, status| button::Style {
            background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                AG_HOVER
            } else {
                AG_ELEVATED
            })),
            text_color: AG_TEXT,
            border: Border {
                color: AG_BORDER_STRONG,
                width: 1.0,
                radius: Radius::from(7.0),
            },
            ..Default::default()
        })
        .into()
}

fn switcher_arrow_btn<'a>(label: &'a str, msg: Message) -> Element<'a, Message> {
    button(text(label).size(13).color(AG_TEXT).center())
        .on_press(msg)
        .padding([3, 9])
        .style(|_, status| button::Style {
            background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                AG_HOVER
            } else {
                AG_ELEVATED
            })),
            text_color: AG_TEXT,
            border: Border {
                color: AG_BORDER_STRONG,
                width: 1.0,
                radius: Radius::from(999.0),
            },
            ..Default::default()
        })
        .into()
}

fn color_hex(c: Color) -> String {
    format!(
        "#{:02X}{:02X}{:02X}",
        (c.r * 255.0).round() as u8,
        (c.g * 255.0).round() as u8,
        (c.b * 255.0).round() as u8
    )
}

fn hsv_to_rgb(h: f32, s: f32, v: f32) -> Color {
    let c = v * s;
    let x = c * (1.0 - (((h / 60.0) % 2.0) - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match (h as u32) % 360 {
        0..=59 => (c, x, 0.0),
        60..=119 => (x, c, 0.0),
        120..=179 => (0.0, c, x),
        180..=239 => (0.0, x, c),
        240..=299 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    Color::from_rgb(r + m, g + m, b + m)
}

fn main() -> iced::Result {
    iced::application(PrototypeApp::boot, PrototypeApp::update, PrototypeApp::view)
        .title("Husky Hailstorm — Interactive 69-Key Stage Prototype (#10)")
        .theme(|_: &PrototypeApp| Theme::Dark)
        .subscription(PrototypeApp::subscription)
        .window_size(Size::new(1440.0, 860.0))
        .run()
}
