//! Custom inline collapsible HSV/Hex color picker shared across `Iluminação` and `RGB per-key`.
//!
//! Renders a collapsed summary row (color preview swatch, `#RRGGBB` monospace readout,
//! `Alterar` / `Edit` toggle) that expands inline to a 2D Saturation/Value canvas square,
//! horizontal Hue bar, and validated `#RRGGBB` text input directly above the 6 curated
//! preset swatches (`docs/design/ui-spec.md` §4.2).

use hhailstorm_core::domain::{PRESET_COLORS, RgbColor};
use iced::mouse;
use iced::widget::canvas::{
    self, Action, Event, Frame, Geometry, Gradient, Path, Stroke, gradient,
};
use iced::widget::{Canvas, Id, button, column, container, row, space, text, text_input};
use iced::{Alignment, Color, Element, Fill, Length, Padding, Point, Rectangle};

use crate::stage::rgb_to_iced;
use crate::theme::{self, AG_BORDER, AG_TEXT, FONT_MONO, FONT_UI_MEDIUM};

pub const SWATCH_IDS: [&str; PRESET_COLORS.len()] = [
    "swatch-0", "swatch-1", "swatch-2", "swatch-3", "swatch-4", "swatch-5",
];

pub const HEX_INPUT_ID: &str = "color-picker-hex-input";

/// HSV color representation (`h` in `[0.0, 360.0)`, `s` and `v` in `[0.0, 1.0]`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HsvColor {
    pub h: f32,
    pub s: f32,
    pub v: f32,
}

impl HsvColor {
    pub fn new(h: f32, s: f32, v: f32) -> Self {
        let mut norm_h = h.rem_euclid(360.0);
        if !norm_h.is_finite() {
            norm_h = 0.0;
        }
        Self {
            h: norm_h,
            s: s.clamp(0.0, 1.0),
            v: v.clamp(0.0, 1.0),
        }
    }

    pub fn from_rgb(rgb: RgbColor) -> Self {
        let r = f32::from(rgb.r) / 255.0;
        let g = f32::from(rgb.g) / 255.0;
        let b = f32::from(rgb.b) / 255.0;

        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;

        let h = if delta < 1e-6 {
            0.0
        } else if (max - r).abs() < 1e-6 {
            60.0 * (((g - b) / delta).rem_euclid(6.0))
        } else if (max - g).abs() < 1e-6 {
            60.0 * (((b - r) / delta) + 2.0)
        } else {
            60.0 * (((r - g) / delta) + 4.0)
        };

        let s = if max < 1e-6 { 0.0 } else { delta / max };
        let v = max;

        Self::new(h, s, v)
    }

    pub fn to_rgb(self) -> RgbColor {
        let (r, g, b) = hsv_to_rgb_f32(self.h, self.s, self.v);
        RgbColor::new(
            (r * 255.0).round().clamp(0.0, 255.0) as u8,
            (g * 255.0).round().clamp(0.0, 255.0) as u8,
            (b * 255.0).round().clamp(0.0, 255.0) as u8,
        )
    }

    pub fn to_iced(self) -> Color {
        let (r, g, b) = hsv_to_rgb_f32(self.h, self.s, self.v);
        Color::from_rgb(r, g, b)
    }

    pub fn hue_only_iced(h: f32) -> Color {
        let (r, g, b) = hsv_to_rgb_f32(h.rem_euclid(360.0), 1.0, 1.0);
        Color::from_rgb(r, g, b)
    }
}

fn hsv_to_rgb_f32(h_deg: f32, s: f32, v: f32) -> (f32, f32, f32) {
    let h = h_deg.rem_euclid(360.0) / 60.0;
    let c = v * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r1, g1, b1) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    (r1 + m, g1 + m, b1 + m)
}

/// Validates and parses a `#RRGGBB` or `RRGGBB` hex color string (trimmed, case-insensitive).
pub fn parse_hex_color(input: &str) -> Option<RgbColor> {
    RgbColor::from_hex(input.trim())
}

#[derive(Debug, Clone, PartialEq)]
pub enum ColorPickerEvent {
    ToggleExpanded,
    Collapse,
    SetSv { s: f32, v: f32 },
    SetHue(f32),
    HexChanged(String),
    SelectPreset(RgbColor),
}

#[derive(Debug, Clone)]
pub struct ColorPickerState {
    expanded: bool,
    hsv: HsvColor,
    hex_input: String,
    hex_valid: bool,
}

impl ColorPickerState {
    pub fn new(initial: RgbColor, expanded: bool) -> Self {
        Self {
            expanded,
            hsv: HsvColor::from_rgb(initial),
            hex_input: initial.to_hex(),
            hex_valid: true,
        }
    }

    pub fn is_expanded(&self) -> bool {
        self.expanded
    }

    pub fn set_expanded(&mut self, expanded: bool) {
        self.expanded = expanded;
        if !expanded && !self.hex_valid {
            self.hex_input = self.color().to_hex();
            self.hex_valid = true;
        }
    }

    /// Collapses the picker if currently expanded; returns `true` if state changed.
    pub fn collapse(&mut self) -> bool {
        if self.expanded {
            self.set_expanded(false);
            true
        } else {
            false
        }
    }

    pub fn hsv(&self) -> HsvColor {
        self.hsv
    }

    pub fn color(&self) -> RgbColor {
        self.hsv.to_rgb()
    }

    pub fn hex_input(&self) -> &str {
        &self.hex_input
    }

    pub fn is_hex_valid(&self) -> bool {
        self.hex_valid
    }

    /// Synchronizes state from an external `RgbColor` change (e.g., Discard or profile load).
    /// Preserves hue/saturation when the quantized RGB already matches.
    pub fn sync_external(&mut self, color: RgbColor) {
        if self.hsv.to_rgb() != color {
            self.hsv = HsvColor::from_rgb(color);
        }
        self.hex_input = color.to_hex();
        self.hex_valid = true;
    }

    /// Applies an interaction event and returns `Some(RgbColor)` whenever the active color updates.
    pub fn update(&mut self, event: ColorPickerEvent) -> Option<RgbColor> {
        match event {
            ColorPickerEvent::ToggleExpanded => {
                self.set_expanded(!self.expanded);
                None
            }
            ColorPickerEvent::Collapse => {
                self.set_expanded(false);
                None
            }
            ColorPickerEvent::SetSv { s, v } => {
                self.hsv = HsvColor::new(self.hsv.h, s, v);
                let rgb = self.hsv.to_rgb();
                self.hex_input = rgb.to_hex();
                self.hex_valid = true;
                Some(rgb)
            }
            ColorPickerEvent::SetHue(h) => {
                self.hsv = HsvColor::new(h, self.hsv.s, self.hsv.v);
                let rgb = self.hsv.to_rgb();
                self.hex_input = rgb.to_hex();
                self.hex_valid = true;
                Some(rgb)
            }
            ColorPickerEvent::HexChanged(raw) => {
                self.hex_input = raw;
                if let Some(rgb) = parse_hex_color(&self.hex_input) {
                    self.hsv = HsvColor::from_rgb(rgb);
                    self.hex_valid = true;
                    Some(rgb)
                } else {
                    self.hex_valid = false;
                    None
                }
            }
            ColorPickerEvent::SelectPreset(rgb) => {
                self.hsv = HsvColor::from_rgb(rgb);
                self.hex_input = rgb.to_hex();
                self.hex_valid = true;
                Some(rgb)
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ColorPickerLabels<'a> {
    pub edit: &'a str,
    pub hide: &'a str,
    pub hex_placeholder: &'a str,
}

/// Renders the collapsible inline HSV/Hex color picker directly above the 6 curated preset swatches.
pub fn view<'a>(
    state: &'a ColorPickerState,
    current_color: RgbColor,
    labels: ColorPickerLabels<'a>,
    disabled: bool,
) -> Element<'a, ColorPickerEvent> {
    let mut swatch_trigger = button(space::horizontal())
        .width(20)
        .height(20)
        .padding(0)
        .style(theme::swatch_button(
            rgb_to_iced(current_color),
            state.is_expanded(),
        ));
    if !disabled {
        swatch_trigger = swatch_trigger.on_press(ColorPickerEvent::ToggleExpanded);
    }

    let toggle_label = if state.is_expanded() {
        labels.hide
    } else {
        labels.edit
    };
    let mut toggle_btn = button(text(toggle_label).size(11).font(FONT_UI_MEDIUM))
        .padding(Padding::from([5, 10]))
        .style(theme::secondary_button(!disabled));
    if !disabled {
        toggle_btn = toggle_btn.on_press(ColorPickerEvent::ToggleExpanded);
    }

    let summary_row = container(
        row![
            swatch_trigger,
            text(current_color.to_hex())
                .size(12)
                .font(FONT_MONO)
                .color(AG_TEXT),
            space::horizontal(),
            toggle_btn,
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .width(Fill)
    .padding(Padding::from([7, 10]))
    .style(theme::card_container);

    let mut picker_col = column![summary_row].spacing(8).width(Fill);

    if state.is_expanded() {
        let sv_canvas = Canvas::new(SvSquareCanvas {
            hsv: state.hsv(),
            disabled,
        })
        .width(Fill)
        .height(Length::Fixed(132.0));

        let hue_canvas = Canvas::new(HueBarCanvas {
            hue: state.hsv().h,
            disabled,
        })
        .width(Fill)
        .height(Length::Fixed(16.0));

        let mut hex_field = text_input(labels.hex_placeholder, state.hex_input())
            .id(Id::new(HEX_INPUT_ID))
            .font(FONT_MONO)
            .size(12)
            .padding(Padding::from([7, 10]))
            .style(theme::hex_text_input(state.is_hex_valid()))
            .width(Fill);
        if !disabled {
            hex_field = hex_field.on_input(ColorPickerEvent::HexChanged);
        }

        let hex_row = row![
            text("HEX")
                .size(11)
                .font(FONT_MONO)
                .color(theme::AG_TEXT_MUTED),
            hex_field,
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Fill);

        let expanded_panel = container(
            column![sv_canvas, hue_canvas, hex_row]
                .spacing(10)
                .width(Fill),
        )
        .width(Fill)
        .padding(10)
        .style(theme::card_container);

        picker_col = picker_col.push(expanded_panel);
    }

    // 6 curated preset swatches directly beneath the collapsible picker
    let mut swatch_row = row![].spacing(8).width(Fill);
    for (idx, &preset) in PRESET_COLORS.iter().enumerate() {
        let selected = current_color == preset;
        let mut sw = button(
            container(space::horizontal())
                .id(Id::new(SWATCH_IDS[idx]))
                .width(Fill)
                .height(Fill),
        )
        .width(Fill)
        .height(26)
        .padding(0)
        .style(theme::swatch_button(rgb_to_iced(preset), selected));
        if !disabled {
            sw = sw.on_press(ColorPickerEvent::SelectPreset(preset));
        }
        swatch_row = swatch_row.push(sw);
    }

    picker_col.push(swatch_row).into()
}

#[derive(Debug, Default)]
struct DragState {
    dragging: bool,
}

struct SvSquareCanvas {
    hsv: HsvColor,
    disabled: bool,
}

impl SvSquareCanvas {
    fn sv_from_point(bounds: Rectangle, pos: Point) -> (f32, f32) {
        let w = bounds.width.max(1.0);
        let h = bounds.height.max(1.0);
        let s = ((pos.x - bounds.x) / w).clamp(0.0, 1.0);
        let v = (1.0 - (pos.y - bounds.y) / h).clamp(0.0, 1.0);
        (s, v)
    }
}

impl canvas::Program<ColorPickerEvent> for SvSquareCanvas {
    type State = DragState;

    fn update(
        &self,
        state: &mut Self::State,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<ColorPickerEvent>> {
        if self.disabled {
            state.dragging = false;
            return None;
        }
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let pos = cursor.position()?;
                if !bounds.contains(pos) {
                    return None;
                }
                state.dragging = true;
                let (s, v) = Self::sv_from_point(bounds, pos);
                Some(Action::publish(ColorPickerEvent::SetSv { s, v }).and_capture())
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if state.dragging => {
                let pos = cursor.position()?;
                let (s, v) = Self::sv_from_point(bounds, pos);
                Some(Action::publish(ColorPickerEvent::SetSv { s, v }).and_capture())
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if state.dragging => {
                state.dragging = false;
                None
            }
            _ => None,
        }
    }

    fn mouse_interaction(
        &self,
        state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if self.disabled {
            return mouse::Interaction::default();
        }
        if state.dragging || cursor.is_over(bounds) {
            mouse::Interaction::Crosshair
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let rect = Rectangle::new(Point::ORIGIN, bounds.size());
        let path = Path::rectangle(rect.position(), rect.size());

        // Layer 1: horizontal saturation ramp (White -> Pure Hue)
        let sat_grad = gradient::Linear::new(Point::ORIGIN, Point::new(rect.width, 0.0))
            .add_stop(0.0, Color::WHITE)
            .add_stop(1.0, HsvColor::hue_only_iced(self.hsv.h));
        frame.fill(&path, Gradient::Linear(sat_grad));

        // Layer 2: vertical value ramp (Transparent -> Black) reproduces exact HSV math
        let val_grad = gradient::Linear::new(Point::ORIGIN, Point::new(0.0, rect.height))
            .add_stop(0.0, Color::from_rgba(0.0, 0.0, 0.0, 0.0))
            .add_stop(1.0, Color::BLACK);
        frame.fill(&path, Gradient::Linear(val_grad));

        // Border hairline
        frame.stroke(
            &path,
            Stroke::default().with_color(AG_BORDER).with_width(1.0),
        );

        // Crisp dual-ring reticle at (s, 1 - v)
        let cx = (self.hsv.s * rect.width).clamp(4.0, (rect.width - 4.0).max(4.0));
        let cy = ((1.0 - self.hsv.v) * rect.height).clamp(4.0, (rect.height - 4.0).max(4.0));
        let reticle = Path::circle(Point::new(cx, cy), 5.5);
        frame.stroke(
            &reticle,
            Stroke::default()
                .with_color(theme::AG_INPUT)
                .with_width(3.0),
        );
        frame.stroke(
            &reticle,
            Stroke::default().with_color(Color::WHITE).with_width(1.6),
        );

        vec![frame.into_geometry()]
    }
}

struct HueBarCanvas {
    hue: f32,
    disabled: bool,
}

impl HueBarCanvas {
    fn hue_from_point(bounds: Rectangle, pos: Point) -> f32 {
        let w = bounds.width.max(1.0);
        let t = ((pos.x - bounds.x) / w).clamp(0.0, 1.0);
        // Keep right edge at 359.9° so thumb stays on the right end instead of wrapping to 0°
        t * 359.9
    }
}

impl canvas::Program<ColorPickerEvent> for HueBarCanvas {
    type State = DragState;

    fn update(
        &self,
        state: &mut Self::State,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<ColorPickerEvent>> {
        if self.disabled {
            state.dragging = false;
            return None;
        }
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let pos = cursor.position()?;
                if !bounds.contains(pos) {
                    return None;
                }
                state.dragging = true;
                let hue = Self::hue_from_point(bounds, pos);
                Some(Action::publish(ColorPickerEvent::SetHue(hue)).and_capture())
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if state.dragging => {
                let pos = cursor.position()?;
                let hue = Self::hue_from_point(bounds, pos);
                Some(Action::publish(ColorPickerEvent::SetHue(hue)).and_capture())
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if state.dragging => {
                state.dragging = false;
                None
            }
            _ => None,
        }
    }

    fn mouse_interaction(
        &self,
        state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if self.disabled {
            return mouse::Interaction::default();
        }
        if state.dragging || cursor.is_over(bounds) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let rect = Rectangle::new(Point::ORIGIN, bounds.size());
        let bar_path = Path::rectangle(rect.position(), rect.size());

        let hue_grad = gradient::Linear::new(Point::ORIGIN, Point::new(rect.width, 0.0))
            .add_stop(0.0, Color::from_rgb(1.0, 0.0, 0.0))
            .add_stop(1.0 / 6.0, Color::from_rgb(1.0, 1.0, 0.0))
            .add_stop(2.0 / 6.0, Color::from_rgb(0.0, 1.0, 0.0))
            .add_stop(3.0 / 6.0, Color::from_rgb(0.0, 1.0, 1.0))
            .add_stop(4.0 / 6.0, Color::from_rgb(0.0, 0.0, 1.0))
            .add_stop(5.0 / 6.0, Color::from_rgb(1.0, 0.0, 1.0))
            .add_stop(1.0, Color::from_rgb(1.0, 0.0, 0.0));
        frame.fill(&bar_path, Gradient::Linear(hue_grad));
        frame.stroke(
            &bar_path,
            Stroke::default().with_color(AG_BORDER).with_width(1.0),
        );

        let tx = ((self.hue / 360.0) * rect.width).clamp(4.0, (rect.width - 4.0).max(4.0));
        let thumb = Path::circle(Point::new(tx, rect.height * 0.5), 5.0);
        frame.fill(&thumb, HsvColor::hue_only_iced(self.hue));
        frame.stroke(
            &thumb,
            Stroke::default()
                .with_color(theme::AG_INPUT)
                .with_width(2.6),
        );
        frame.stroke(
            &thumb,
            Stroke::default().with_color(Color::WHITE).with_width(1.5),
        );

        vec![frame.into_geometry()]
    }
}
