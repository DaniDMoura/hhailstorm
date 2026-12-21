//! THROWAWAY PROTOTYPE — Interactive 69-key ABNT2 Canvas overlay & `tiny-skia` CPU fallback.
//!
//! Responsibilities:
//! 1. Automatic `tiny-skia` CPU software fallback (renders `assets/husky-hailstorm.png` +
//!    per-key alpha-blended RGB polygons when `iced::Renderer::Secondary` is active OR when
//!    the user enables "Preview CPU Fallback").
//! 2. Interactive pointer handling: hover, single-key selection, Shift+click multi-selection,
//!    left-drag painting and right-drag erasing for the Per-Key Map.
//! 3. Hitbox alignment wireframe mode showing all 69 normalized polygons (incl. 6-vertex ISO Enter).
//! 4. Three distinct semi-opaque obsidian override badge treatments (`rgba(8,8,10,0.88)` + `#35363F`)
//!    for Base Layer / FN Layer Key Bindings + locked firmware-reserved factory Fn indicators.

use std::collections::BTreeSet;

use iced::alignment;
use iced::mouse;
use iced::widget::canvas::{self, Action, Event, Frame, Geometry, Path, Stroke, Text};
use iced::widget::image;
use iced::{Color, Font, Point, Rectangle, Size};

use crate::layout::{KEYS, KEY_COUNT, KeyShape, NormRect, PhysicalKeySpec, StageTransform};
use crate::{BadgeKind, KeyBadge, StageMode, StageVariant};

#[derive(Debug, Clone)]
pub enum StageEvent {
    HoverChanged(Option<usize>, Option<(f32, f32)>),
    KeyClicked {
        index: usize,
        shift: bool,
        right_button: bool,
    },
    DragPaint {
        index: usize,
        erase: bool,
    },
    DragEnded,
    StageBoundsChanged(Size),
}

#[derive(Debug, Default)]
pub struct CanvasState {
    dragging_paint: bool,
    dragging_erase: bool,
    last_drag_key: Option<usize>,
    last_hovered: Option<usize>,
    shift_held: bool,
    last_size: Option<(u32, u32)>,
}

pub struct StageCanvas<'a> {
    pub photo_handle: &'a image::Handle,
    pub colors: &'a [Option<Color>; KEY_COUNT],
    pub brightness: f32,
    pub variant: StageVariant,
    pub mode: StageMode,
    pub hovered: Option<usize>,
    pub selected: &'a BTreeSet<usize>,
    pub badges: &'a [Option<KeyBadge>; KEY_COUNT],
    pub show_wireframe: bool,
    pub show_badges_always: bool,
    pub force_cpu_fallback: bool,
}

impl<'a> canvas::Program<StageEvent> for StageCanvas<'a> {
    type State = CanvasState;

    fn update(
        &self,
        state: &mut Self::State,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<StageEvent>> {
        let local_bounds = Rectangle::new(Point::ORIGIN, bounds.size());
        let tf = StageTransform::fit(local_bounds);

        let cur_sz = (bounds.width.round() as u32, bounds.height.round() as u32);
        if matches!(event, Event::Window(iced::window::Event::RedrawRequested(_)))
            && state.last_size != Some(cur_sz)
        {
            state.last_size = Some(cur_sz);
            return Some(Action::publish(StageEvent::StageBoundsChanged(bounds.size())));
        }

        match event {
            Event::Keyboard(iced::keyboard::Event::ModifiersChanged(mods)) => {
                state.shift_held = mods.shift();
                None
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let local_pos = cursor.position_in(bounds);
                let hit = local_pos.and_then(|p| tf.hit_test(p));
                let norm = local_pos.map(|p| tf.to_norm(p));

                if state.dragging_paint || state.dragging_erase {
                    if let Some(idx) = hit {
                        if state.last_drag_key != Some(idx) {
                            state.last_drag_key = Some(idx);
                            state.last_hovered = Some(idx);
                            return Some(
                                Action::publish(StageEvent::DragPaint {
                                    index: idx,
                                    erase: state.dragging_erase,
                                })
                                .and_capture(),
                            );
                        }
                    }
                    if hit != state.last_hovered {
                        state.last_hovered = hit;
                        return Some(Action::publish(StageEvent::HoverChanged(hit, norm)));
                    }
                    return None;
                }

                if hit != state.last_hovered {
                    state.last_hovered = hit;
                    return Some(Action::publish(StageEvent::HoverChanged(hit, norm)));
                }
                None
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                if state.last_hovered.is_some() {
                    state.last_hovered = None;
                    return Some(Action::publish(StageEvent::HoverChanged(None, None)));
                }
                None
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let local_pos = cursor.position_in(bounds)?;
                let idx = tf.hit_test(local_pos)?;
                if self.mode == StageMode::PerKeyRgb {
                    state.dragging_paint = true;
                    state.dragging_erase = false;
                    state.last_drag_key = Some(idx);
                }
                Some(
                    Action::publish(StageEvent::KeyClicked {
                        index: idx,
                        shift: state.shift_held,
                        right_button: false,
                    })
                    .and_capture(),
                )
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                let local_pos = cursor.position_in(bounds)?;
                let idx = tf.hit_test(local_pos)?;
                if self.mode == StageMode::PerKeyRgb {
                    state.dragging_paint = false;
                    state.dragging_erase = true;
                    state.last_drag_key = Some(idx);
                }
                Some(
                    Action::publish(StageEvent::KeyClicked {
                        index: idx,
                        shift: false,
                        right_button: true,
                    })
                    .and_capture(),
                )
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left | mouse::Button::Right)) => {
                if state.dragging_paint || state.dragging_erase {
                    state.dragging_paint = false;
                    state.dragging_erase = false;
                    state.last_drag_key = None;
                    return Some(Action::publish(StageEvent::DragEnded));
                }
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
        if state.dragging_paint || state.dragging_erase {
            return mouse::Interaction::Crosshair;
        }
        if let Some(local_pos) = cursor.position_in(bounds) {
            let tf = StageTransform::fit(Rectangle::new(Point::ORIGIN, bounds.size()));
            if tf.hit_test(local_pos).is_some() {
                return mouse::Interaction::Pointer;
            }
        }
        mouse::Interaction::default()
    }

    fn draw(
        &self,
        state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let local_bounds = Rectangle::new(Point::ORIGIN, bounds.size());
        let tf = StageTransform::fit(local_bounds);

        // Automatically detect tiny-skia CPU renderer (`Renderer::Secondary`) at runtime!
        let is_real_cpu = matches!(renderer, iced::Renderer::Secondary(_));
        let use_cpu_fallback = is_real_cpu || self.force_cpu_fallback;

        // 1. CPU Software Fallback (tiny-skia): draw photo + clean SrcOver RGB overlays
        if use_cpu_fallback {
            frame.fill_rectangle(
                Point::ORIGIN,
                bounds.size(),
                Color::from_rgb8(8, 8, 10),
            );
            frame.draw_image(tf.photo_rect, self.photo_handle);

            if self.brightness > 0.001 {
                for key in KEYS.iter() {
                    if let Some(c) = self.colors[key.index] {
                        let path = key_path(&tf, key);
                        match self.variant {
                            StageVariant::A => {
                                // Dual-layer soft glow stroke + translucent face tint
                                frame.stroke(
                                    &path,
                                    Stroke::default()
                                        .with_color(Color {
                                            a: 0.42 * self.brightness,
                                            ..c
                                        })
                                        .with_width((tf.photo_rect.width * 0.0055).clamp(2.5, 6.0)),
                                );
                                frame.fill(
                                    &path,
                                    Color {
                                        a: 0.24 * self.brightness,
                                        ..c
                                    },
                                );
                            }
                            StageVariant::B => {
                                // Vivid skirt halo ring + whisper-light keycap tint
                                frame.stroke(
                                    &path,
                                    Stroke::default()
                                        .with_color(Color {
                                            a: 0.78 * self.brightness,
                                            ..c
                                        })
                                        .with_width((tf.photo_rect.width * 0.0042).clamp(2.0, 5.0)),
                                );
                                frame.fill(
                                    &path,
                                    Color {
                                        a: 0.10 * self.brightness,
                                        ..c
                                    },
                                );
                            }
                            StageVariant::C => {
                                // High-contrast flat color wash
                                frame.fill(
                                    &path,
                                    Color {
                                        a: 0.44 * self.brightness,
                                        ..c
                                    },
                                );
                            }
                        }
                    }
                }
            }
        }

        // 2. Override Badges & FN-Layer Reserved Key Indicators
        let show_badges = self.show_badges_always || self.mode != StageMode::PerKeyRgb;
        if show_badges {
            for key in KEYS.iter() {
                // On FN Layer, show subtle lock chip on firmware-reserved factory Fn keys
                if self.mode == StageMode::FnLayer && key.factory_fn_reserved {
                    draw_fn_locked_indicator(&mut frame, &tf, key, self.variant);
                    continue;
                }
                if let Some(badge) = &self.badges[key.index] {
                    draw_override_badge(&mut frame, &tf, key, badge, self.variant);
                }
            }
        }

        // 3. Selected Keys & Hover State (distinct styling per variant)
        for &sel_idx in self.selected {
            let key = &KEYS[sel_idx];
            draw_selection(&mut frame, &tf, key, self.variant);
        }

        if let Some(hov_idx) = self.hovered {
            let key = &KEYS[hov_idx];
            let is_selected = self.selected.contains(&hov_idx);
            draw_hover(
                &mut frame,
                &tf,
                key,
                self.variant,
                is_selected,
                state.dragging_paint || state.dragging_erase,
            );
        }

        // 4. Hitbox Alignment Debug Wireframe (69 keys + 6-vertex ISO Enter highlight)
        if self.show_wireframe {
            let unit_px = tf.photo_rect.width / 19.6;
            let label_size = (unit_px * 0.19).clamp(7.5, 11.0);
            for key in KEYS.iter() {
                let path = key_path(&tf, key);
                let stroke_col = if key.is_iso_enter() {
                    Color::from_rgb8(0, 224, 255)
                } else {
                    Color::from_rgba8(32, 232, 148, 0.85)
                };
                frame.stroke(
                    &path,
                    Stroke::default()
                        .with_color(stroke_col)
                        .with_width(if key.is_iso_enter() { 2.0 } else { 1.15 }),
                );
                let br = tf.rect_to_local(key.badge_rect());
                frame.fill_text(Text {
                    content: format!("{},{}", key.row, key.col),
                    position: Point::new(br.x + 3.0, br.y + 2.0),
                    color: if key.is_iso_enter() {
                        Color::from_rgb8(0, 224, 255)
                    } else {
                        Color::from_rgb8(16, 16, 20)
                    },
                    size: iced::Pixels(label_size),
                    font: Font::MONOSPACE,
                    ..Text::default()
                });
            }
        }

        vec![frame.into_geometry()]
    }
}

fn key_path(tf: &StageTransform, key: &PhysicalKeySpec) -> Path {
    match key.shape {
        KeyShape::Rect(r) => {
            let lr = tf.rect_to_local(r);
            rounded_rect_path(lr, (lr.height * 0.10).clamp(2.5, 6.0))
        }
        KeyShape::IsoEnter { poly, .. } => Path::new(|b| {
            let p0 = tf.to_local(poly[0].0, poly[0].1);
            b.move_to(p0);
            for &(nx, ny) in &poly[1..] {
                b.line_to(tf.to_local(nx, ny));
            }
            b.close();
        }),
    }
}

fn rounded_rect_path(r: Rectangle, radius: f32) -> Path {
    let rad = radius.min(r.width * 0.45).min(r.height * 0.45);
    Path::new(|b| {
        b.move_to(Point::new(r.x + rad, r.y));
        b.line_to(Point::new(r.x + r.width - rad, r.y));
        b.quadratic_curve_to(
            Point::new(r.x + r.width, r.y),
            Point::new(r.x + r.width, r.y + rad),
        );
        b.line_to(Point::new(r.x + r.width, r.y + r.height - rad));
        b.quadratic_curve_to(
            Point::new(r.x + r.width, r.y + r.height),
            Point::new(r.x + r.width - rad, r.y + r.height),
        );
        b.line_to(Point::new(r.x + rad, r.y + r.height));
        b.quadratic_curve_to(
            Point::new(r.x, r.y + r.height),
            Point::new(r.x, r.y + r.height - rad),
        );
        b.line_to(Point::new(r.x, r.y + rad));
        b.quadratic_curve_to(Point::new(r.x, r.y), Point::new(r.x + rad, r.y));
        b.close();
    })
}

fn badge_accent(kind: BadgeKind) -> Color {
    match kind {
        BadgeKind::Standard => Color::from_rgb8(242, 242, 244), // #F2F2F4 crisp white
        BadgeKind::Combo => Color::from_rgb8(167, 139, 250),    // soft violet
        BadgeKind::Media => Color::from_rgb8(56, 189, 248),     // sky blue
        BadgeKind::Macro => Color::from_rgb8(251, 191, 36),     // amber
        BadgeKind::FnKey => Color::from_rgb8(52, 211, 153),     // emerald
        BadgeKind::Disabled => Color::from_rgb8(248, 113, 113), // coral red
    }
}

fn draw_override_badge(
    frame: &mut Frame,
    tf: &StageTransform,
    key: &PhysicalKeySpec,
    badge: &KeyBadge,
    variant: StageVariant,
) {
    let kr = tf.rect_to_local(key.badge_rect());
    let obsidian_bg = Color::from_rgba8(8, 8, 10, 0.88); // rgba(8, 8, 10, 0.88)
    let obsidian_border = Color::from_rgb8(53, 54, 63); // #35363F
    let accent = badge_accent(badge.kind);

    match variant {
        StageVariant::A => {
            // Compact bottom-anchored obsidian pill leaving top stock legend legible
            let pad_x = (kr.width * 0.08).clamp(2.5, 6.0);
            let pill_w = (kr.width - pad_x * 2.0).max(16.0);
            let pill_h = (kr.height * 0.37).clamp(13.0, 22.0);
            let pill = Rectangle::new(
                Point::new(kr.x + (kr.width - pill_w) * 0.5, kr.y + kr.height - pill_h - 3.5),
                Size::new(pill_w, pill_h),
            );
            let path = rounded_rect_path(pill, 4.0);
            frame.fill(&path, obsidian_bg);
            frame.stroke(
                &path,
                Stroke::default().with_color(obsidian_border).with_width(1.0),
            );

            // Subtle 2px left category accent bar inside pill
            let bar = Rectangle::new(
                Point::new(pill.x + 2.5, pill.y + 3.0),
                Size::new(2.0, (pill.height - 6.0).max(4.0)),
            );
            frame.fill_rectangle(bar.position(), bar.size(), accent);

            let font_px = (pill.height * 0.58).clamp(8.0, 11.5);
            frame.fill_text(Text {
                content: badge.short_label.clone(),
                position: Point::new(pill.x + pill.width * 0.5 + 1.5, pill.y + pill.height * 0.5),
                color: Color::from_rgb8(242, 242, 244),
                size: iced::Pixels(font_px),
                font: Font::MONOSPACE,
                align_x: iced::widget::text::Alignment::Center,
                align_y: alignment::Vertical::Center,
                ..Text::default()
            });
        }
        StageVariant::B => {
            // Top-right floating obsidian pill + category dot + bottom rim accent strip
            let pill_h = (kr.height * 0.34).clamp(13.0, 20.0);
            let char_w = pill_h * 0.54;
            let pill_w = (badge.short_label.len() as f32 * char_w + 13.0)
                .clamp(22.0, (kr.width * 0.94).max(24.0));
            let pill = Rectangle::new(
                Point::new(kr.x + kr.width - pill_w - 2.0, kr.y + 2.5),
                Size::new(pill_w, pill_h),
            );
            let path = rounded_rect_path(pill, pill_h * 0.5);
            frame.fill(&path, Color::from_rgba8(8, 8, 10, 0.91));
            frame.stroke(
                &path,
                Stroke::default().with_color(obsidian_border).with_width(1.0),
            );

            // Tiny status dot inside left of pill
            let dot = Path::circle(
                Point::new(pill.x + 6.0, pill.y + pill.height * 0.5),
                2.2,
            );
            frame.fill(&dot, accent);

            let font_px = (pill.height * 0.58).clamp(8.0, 11.0);
            frame.fill_text(Text {
                content: badge.short_label.clone(),
                position: Point::new(pill.x + pill.width * 0.5 + 3.0, pill.y + pill.height * 0.5),
                color: Color::from_rgb8(242, 242, 244),
                size: iced::Pixels(font_px),
                font: Font::MONOSPACE,
                align_x: iced::widget::text::Alignment::Center,
                align_y: alignment::Vertical::Center,
                ..Text::default()
            });

            // Crisp bottom edge accent bar
            let strip_w = (kr.width * 0.56).clamp(12.0, 46.0);
            let strip = Rectangle::new(
                Point::new(kr.x + (kr.width - strip_w) * 0.5, kr.y + kr.height - 4.0),
                Size::new(strip_w, 2.2),
            );
            frame.fill(&rounded_rect_path(strip, 1.1), Color { a: 0.92, ..accent });
        }
        StageVariant::C => {
            // Full-face obsidian overlay card covering ~82% of the keycap for instant scan speed
            let inset_x = (kr.width * 0.08).clamp(3.0, 7.0);
            let inset_y = (kr.height * 0.09).clamp(3.0, 7.0);
            let card = Rectangle::new(
                Point::new(kr.x + inset_x, kr.y + inset_y),
                Size::new(
                    (kr.width - inset_x * 2.0).max(16.0),
                    (kr.height - inset_y * 2.0).max(16.0),
                ),
            );
            let path = rounded_rect_path(card, 5.0);
            frame.fill(&path, obsidian_bg);
            frame.stroke(
                &path,
                Stroke::default().with_color(obsidian_border).with_width(1.1),
            );

            // Tiny muted stock legend in top-left corner
            let sub_px = (card.height * 0.22).clamp(7.0, 9.5);
            frame.fill_text(Text {
                content: key.label.to_string(),
                position: Point::new(card.x + 4.0, card.y + 3.0),
                color: Color::from_rgb8(138, 140, 148),
                size: iced::Pixels(sub_px),
                font: Font::MONOSPACE,
                ..Text::default()
            });

            // Bold centered target binding label
            let main_px = (card.height * 0.30).clamp(9.0, 13.0);
            frame.fill_text(Text {
                content: badge.short_label.clone(),
                position: Point::new(
                    card.x + card.width * 0.5,
                    card.y + card.height * 0.62,
                ),
                color: accent,
                size: iced::Pixels(main_px),
                font: Font::MONOSPACE,
                align_x: iced::widget::text::Alignment::Center,
                align_y: alignment::Vertical::Center,
                ..Text::default()
            });
        }
    }
}

fn draw_fn_locked_indicator(
    frame: &mut Frame,
    tf: &StageTransform,
    key: &PhysicalKeySpec,
    variant: StageVariant,
) {
    let kr = tf.rect_to_local(key.badge_rect());
    let path = key_path(tf, key);

    // Subtle dark veil signaling firmware-reserved factory Fn precedence (read-only)
    frame.fill(&path, Color::from_rgba8(8, 8, 10, 0.38));

    let label = if key.factory_fn_legend.is_empty() {
        "FW".to_string()
    } else {
        key.factory_fn_legend.to_string()
    };

    let pill_h = (kr.height * 0.30).clamp(11.0, 17.0);
    let pill_w = (kr.width * 0.80).clamp(18.0, 56.0);
    let pill_y = match variant {
        StageVariant::B => kr.y + 3.0,
        _ => kr.y + kr.height - pill_h - 3.5,
    };
    let pill = Rectangle::new(
        Point::new(kr.x + (kr.width - pill_w) * 0.5, pill_y),
        Size::new(pill_w, pill_h),
    );
    let pill_path = rounded_rect_path(pill, 3.5);
    frame.fill(&pill_path, Color::from_rgba8(20, 20, 23, 0.82));
    frame.stroke(
        &pill_path,
        Stroke::default()
            .with_color(Color::from_rgba8(53, 54, 63, 0.9))
            .with_width(0.9),
    );

    let font_px = (pill.height * 0.58).clamp(7.5, 10.0);
    frame.fill_text(Text {
        content: format!("· {label}"),
        position: Point::new(pill.x + pill.width * 0.5, pill.y + pill.height * 0.5),
        color: Color::from_rgb8(138, 140, 148), // #8A8C94 muted
        size: iced::Pixels(font_px),
        font: Font::MONOSPACE,
        align_x: iced::widget::text::Alignment::Center,
        align_y: alignment::Vertical::Center,
        ..Text::default()
    });
}

fn draw_selection(
    frame: &mut Frame,
    tf: &StageTransform,
    key: &PhysicalKeySpec,
    variant: StageVariant,
) {
    let path = key_path(tf, key);
    match variant {
        StageVariant::A => {
            frame.fill(&path, Color::from_rgba8(255, 255, 255, 0.10));
            frame.stroke(
                &path,
                Stroke::default()
                    .with_color(Color::WHITE)
                    .with_width(2.0),
            );
        }
        StageVariant::B => {
            // Double-ring high-contrast studio selection halo
            frame.stroke(
                &path,
                Stroke::default()
                    .with_color(Color::from_rgba8(255, 255, 255, 0.35))
                    .with_width(5.0),
            );
            frame.stroke(
                &path,
                Stroke::default()
                    .with_color(Color::WHITE)
                    .with_width(2.0),
            );
        }
        StageVariant::C => {
            frame.fill(&path, Color::from_rgba8(255, 255, 255, 0.16));
            frame.stroke(
                &path,
                Stroke::default()
                    .with_color(Color::from_rgb8(242, 242, 244))
                    .with_width(2.2),
            );
        }
    }
}

fn draw_hover(
    frame: &mut Frame,
    tf: &StageTransform,
    key: &PhysicalKeySpec,
    variant: StageVariant,
    already_selected: bool,
    is_dragging: bool,
) {
    let path = key_path(tf, key);
    let stroke_col = if is_dragging {
        Color::from_rgb8(56, 189, 248)
    } else if already_selected {
        Color::WHITE
    } else {
        Color::from_rgba8(242, 242, 244, 0.78)
    };

    if !already_selected {
        frame.fill(
            &path,
            Color::from_rgba8(255, 255, 255, match variant {
                StageVariant::A => 0.08,
                StageVariant::B => 0.05,
                StageVariant::C => 0.12,
            }),
        );
    }

    frame.stroke(
        &path,
        Stroke::default()
            .with_color(stroke_col)
            .with_width(if is_dragging { 2.4 } else { 1.5 }),
    );
}

#[allow(dead_code)]
fn _keep_norm_rect(_: NormRect) {}
