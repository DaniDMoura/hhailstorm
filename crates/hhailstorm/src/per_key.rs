//! Screen 2 (`RGB per-key` / `Per-Key RGB`) inspector, Quick Zones, and telemetry view.
//!
//! Matches `docs/design/ui-spec.md` §5 Screen 2.

use hhailstorm_core::domain::{Lighting, MAX_BRIGHTNESS, RgbColor};
use hhailstorm_core::matrix::{PHYSICAL_KEY_COUNT, PhysicalKey};
use iced::widget::{button, column, container, row, scrollable, slider, space, text};
use iced::{Alignment, Element, Fill, Length, Padding};

use crate::color_picker::{self, ColorPickerEvent, ColorPickerLabels, ColorPickerState};
use crate::i18n::Strings;
use crate::stage::{StageSelection, zone_arrows, zone_modifiers, zone_numbers, zone_wasd};
use crate::theme::{
    self, AG_TEXT, AG_TEXT_MUTED, FONT_MONO, FONT_UI, FONT_UI_MEDIUM, FONT_UI_SEMIBOLD,
};

/// Active painting tool on Screen 2 (`RGB per-key`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PerKeyTool {
    Paint,
    Erase,
    Eyedropper,
}

impl PerKeyTool {
    pub const ALL: [PerKeyTool; 3] = [Self::Paint, Self::Erase, Self::Eyedropper];
}

/// Select-then-color Quick Zones from `docs/design/ui-spec.md` §5 Screen 2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuickZone {
    Wasd,
    Arrows,
    Numbers,
    Modifiers,
}

impl QuickZone {
    pub const ALL: [QuickZone; 4] = [Self::Wasd, Self::Arrows, Self::Numbers, Self::Modifiers];

    pub const fn keys(self) -> &'static [PhysicalKey] {
        match self {
            Self::Wasd => zone_wasd(),
            Self::Arrows => zone_arrows(),
            Self::Numbers => zone_numbers(),
            Self::Modifiers => zone_modifiers(),
        }
    }
}

/// Formats the current selection label for the Selection Card (`Nenhuma` when empty).
pub fn selection_card_label(
    selection: &StageSelection,
    active_zone: Option<QuickZone>,
    s: Strings,
) -> String {
    if selection.is_empty() {
        return s.selection_none.to_string();
    }
    if let Some(zone) = active_zone {
        return format!(
            "{} · {} {}",
            s.quick_zone_name(zone),
            selection.len(),
            s.keys_unit
        );
    }
    if selection.len() == 1
        && let Some(key) = selection.primary()
    {
        return key.meta().label.to_string();
    }
    format!("{} {}", selection.len(), s.keys_unit)
}

/// Formats the current selection label for the compact telemetry card (`—` when empty).
pub fn selection_telemetry_label(
    selection: &StageSelection,
    active_zone: Option<QuickZone>,
    s: Strings,
) -> String {
    if selection.is_empty() {
        return "—".to_string();
    }
    if let Some(zone) = active_zone {
        return s.quick_zone_name(zone).to_string();
    }
    if selection.len() == 1
        && let Some(key) = selection.primary()
    {
        return key.meta().label.to_string();
    }
    format!("{} {}", selection.len(), s.keys_unit)
}

/// Parameters for rendering the Screen 2 (`RGB per-key`) inspector rail.
pub struct PerKeyInspectorProps<'a, M> {
    pub lighting: &'a Lighting,
    pub tool: PerKeyTool,
    pub active_zone: Option<QuickZone>,
    pub selection: &'a StageSelection,
    pub color_picker: &'a ColorPickerState,
    pub locked: bool,
    pub strings: Strings,
    pub footer: Element<'a, M>,
    pub on_clear_all: M,
    pub on_fill_all: M,
    pub on_select_tool: fn(PerKeyTool) -> M,
    pub on_select_zone: fn(QuickZone) -> M,
    pub on_color_picker: fn(ColorPickerEvent) -> M,
    pub on_set_brightness: fn(u8) -> M,
}

pub fn view_inspector<'a, M: Clone + 'a>(props: PerKeyInspectorProps<'a, M>) -> Element<'a, M> {
    let s = props.strings;
    let locked = props.locked;
    let lighting = props.lighting;

    // 1. Header + Clear All ("Limpar")
    let mut clear_btn = button(text(s.per_key_clear_all).size(11).font(FONT_UI_MEDIUM))
        .padding(Padding::from([5, 10]))
        .style(theme::secondary_button(!locked));
    if !locked {
        clear_btn = clear_btn.on_press(props.on_clear_all);
    }

    let header = row![
        text(s.per_key_title)
            .size(16)
            .font(FONT_UI_SEMIBOLD)
            .color(AG_TEXT),
        space::horizontal(),
        clear_btn,
    ]
    .align_y(Alignment::Center)
    .width(Fill);

    // 2. 3-way Tool selector (Pintar / Borracha / Conta-gotas)
    let mut tool_row = row![].spacing(6).width(Fill);
    for tool in PerKeyTool::ALL {
        let selected = props.tool == tool;
        let mut btn = button(text(s.tool_name(tool)).size(12).font(if selected {
            FONT_UI_MEDIUM
        } else {
            FONT_UI
        }))
        .width(Fill)
        .padding(Padding::from([8, 8]))
        .style(theme::segmented_button(selected, locked));
        if !locked {
            btn = btn.on_press((props.on_select_tool)(tool));
        }
        tool_row = tool_row.push(btn);
    }

    let tool_section = column![
        text(s.per_key_tool_label)
            .size(12)
            .font(FONT_UI_MEDIUM)
            .color(AG_TEXT_MUTED),
        tool_row,
    ]
    .spacing(6)
    .width(Fill);

    // 3. 2×2 Quick Zones grid (select-then-color)
    let mut zones_grid = column![].spacing(6).width(Fill);
    for pair in QuickZone::ALL.chunks(2) {
        let mut zone_row = row![].spacing(6).width(Fill);
        for &zone in pair {
            let selected = props.active_zone == Some(zone) && !props.selection.is_empty();
            let mut btn = button(text(s.quick_zone_name(zone)).size(12).font(if selected {
                FONT_UI_MEDIUM
            } else {
                FONT_UI
            }))
            .width(Fill)
            .padding(Padding::from([8, 10]))
            .style(theme::effect_tile_button(selected, locked));
            if !locked {
                btn = btn.on_press((props.on_select_zone)(zone));
            }
            zone_row = zone_row.push(btn);
        }
        zones_grid = zones_grid.push(zone_row);
    }

    let zones_section = column![
        text(s.quick_zones_label)
            .size(12)
            .font(FONT_UI_MEDIUM)
            .color(AG_TEXT_MUTED),
        zones_grid,
    ]
    .spacing(6)
    .width(Fill);

    // 4. Selection Card + Fill All ("Aplicar em Tudo")
    let mut fill_all_btn = button(text(s.per_key_fill_all).size(11).font(FONT_UI_MEDIUM))
        .padding(Padding::from([6, 10]))
        .style(theme::secondary_button(!locked));
    if !locked {
        fill_all_btn = fill_all_btn.on_press(props.on_fill_all);
    }

    let sel_summary = selection_card_label(props.selection, props.active_zone, s);
    let selection_card = container(
        row![
            column![
                text(s.selection_card_label)
                    .size(11)
                    .font(FONT_UI)
                    .color(AG_TEXT_MUTED),
                text(sel_summary).size(12).font(FONT_MONO).color(AG_TEXT),
            ]
            .spacing(3),
            space::horizontal(),
            fill_all_btn,
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Fill),
    )
    .width(Fill)
    .padding(Padding::from([10, 12]))
    .style(theme::inspector_card_container);

    // 5. Key Color (expanded-by-default HSV/Hex picker + 6 curated presets)
    let brush_color: RgbColor = props.color_picker.color();
    let picker = color_picker::view(
        props.color_picker,
        brush_color,
        ColorPickerLabels {
            edit: s.color_picker_edit,
            hide: s.color_picker_hide,
            hex_placeholder: "#RRGGBB",
        },
        locked,
    )
    .map(props.on_color_picker);

    let color_section = column![
        text(s.key_color_label)
            .size(12)
            .font(FONT_UI_MEDIUM)
            .color(AG_TEXT_MUTED),
        picker,
    ]
    .spacing(8)
    .width(Fill);

    // 6. Shared discrete Brightness (0..=4) slider
    let current_bright = lighting.brightness;
    let on_set_bright = props.on_set_brightness;
    let bright_row = row![
        text(s.brightness_label)
            .size(12)
            .font(FONT_UI_MEDIUM)
            .color(AG_TEXT_MUTED),
        space::horizontal(),
        text(s.brightness_value(current_bright))
            .size(12)
            .font(FONT_MONO)
            .color(AG_TEXT),
    ]
    .width(Fill);

    let bright_slider = slider(0..=MAX_BRIGHTNESS, current_bright, move |v| {
        if locked {
            on_set_bright(current_bright)
        } else {
            on_set_bright(v)
        }
    })
    .step(1u8)
    .style(theme::discrete_slider)
    .width(Fill);

    let bright_section = column![bright_row, bright_slider].spacing(6).width(Fill);

    let body = column![
        tool_section,
        zones_section,
        selection_card,
        color_section,
        bright_section,
    ]
    .spacing(14)
    .width(Fill);

    let inspector_col = column![
        header,
        scrollable(body).height(Fill),
        container(space::horizontal())
            .width(Fill)
            .height(1)
            .style(theme::divider_rule),
        props.footer,
    ]
    .spacing(14)
    .height(Fill);

    container(inspector_col)
        .width(Length::Fixed(376.0))
        .height(Fill)
        .padding(20)
        .style(theme::inspector_panel)
        .into()
}

/// Renders the 4 Screen 2 telemetry cards (`Seleção`, `Teclas Acesas`, `Cor Ativa`, `Ferramenta`).
pub fn view_telemetry<'a, M: 'a>(
    lighting: &Lighting,
    selection: &StageSelection,
    active_zone: Option<QuickZone>,
    brush_color: RgbColor,
    tool: PerKeyTool,
    s: Strings,
) -> Element<'a, M> {
    let sel_val = selection_telemetry_label(selection, active_zone, s);
    let lit_val = format!("{} / {}", lighting.per_key.lit_count(), PHYSICAL_KEY_COUNT);
    let color_val = brush_color.to_hex();
    let tool_val = s.tool_name(tool).to_string();

    row![
        telemetry_card(s.card_selection, sel_val),
        telemetry_card(s.card_lit_keys, lit_val),
        telemetry_card(s.card_active_color, color_val),
        telemetry_card(s.card_tool, tool_val),
    ]
    .spacing(10)
    .width(Fill)
    .into()
}

fn telemetry_card<'a, M: 'a>(label: &'static str, value: String) -> Element<'a, M> {
    container(
        column![
            text(label).size(11).font(FONT_UI).color(AG_TEXT_MUTED),
            text(value).size(13).font(FONT_MONO).color(AG_TEXT),
        ]
        .spacing(4),
    )
    .width(Fill)
    .padding(Padding::from([10, 12]))
    .style(theme::card_container)
    .into()
}
