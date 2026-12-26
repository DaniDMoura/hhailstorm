//! Deepened dark-only `hailstorm-antigravity` visual tokens and `iced 0.14` widget styles.
//!
//! Matches `docs/design/ui-spec.md` §1 and §4.

use iced::widget::{button, container, scrollable, slider, text_input, toggler};
use iced::{Border, Color, Font, Shadow, Theme, Vector, font, theme};

#[allow(clippy::disallowed_methods)]
mod palette {
    use iced::Color;

    // Surface ramp
    pub const AG_STAGE: Color = Color::from_rgb(5.0 / 255.0, 5.0 / 255.0, 7.0 / 255.0); // #050507
    pub const AG_INPUT: Color = Color::from_rgb(8.0 / 255.0, 8.0 / 255.0, 10.0 / 255.0); // #08080A
    pub const AG_SHELL: Color = Color::from_rgb(13.0 / 255.0, 13.0 / 255.0, 16.0 / 255.0); // #0D0D10
    pub const AG_CARD: Color = Color::from_rgb(19.0 / 255.0, 19.0 / 255.0, 22.0 / 255.0); // #131316
    pub const AG_ELEVATED: Color = Color::from_rgb(26.0 / 255.0, 27.0 / 255.0, 32.0 / 255.0); // #1A1B20
    pub const AG_HOVER: Color = Color::from_rgb(32.0 / 255.0, 33.0 / 255.0, 39.0 / 255.0); // #202127

    // Borders & hairlines
    pub const AG_BORDER: Color = Color::from_rgb(38.0 / 255.0, 39.0 / 255.0, 45.0 / 255.0); // #26272D
    pub const AG_BORDER_STRONG: Color = Color::from_rgb(53.0 / 255.0, 54.0 / 255.0, 63.0 / 255.0); // #35363F

    // Ink & primary
    pub const AG_TEXT: Color = Color::from_rgb(242.0 / 255.0, 242.0 / 255.0, 244.0 / 255.0); // #F2F2F4
    pub const AG_TEXT_SOFT: Color = Color::from_rgb(200.0 / 255.0, 202.0 / 255.0, 210.0 / 255.0); // #C8CAD2
    pub const AG_TEXT_MUTED: Color = Color::from_rgb(138.0 / 255.0, 140.0 / 255.0, 148.0 / 255.0); // #8A8C94
    pub const AG_PRIMARY: Color = Color::WHITE; // #FFFFFF
    pub(super) const AG_PRIMARY_HOVER: Color =
        Color::from_rgb(230.0 / 255.0, 230.0 / 255.0, 235.0 / 255.0); // #E6E6EB
    pub const AG_ON_PRIMARY: Color = AG_INPUT; // #08080A

    // Status indicators
    pub const STATUS_SYNCED: Color = Color::from_rgb(52.0 / 255.0, 211.0 / 255.0, 153.0 / 255.0); // #34D399
    pub const STATUS_WARN: Color = Color::from_rgb(251.0 / 255.0, 191.0 / 255.0, 36.0 / 255.0); // #FBBF24
    pub const STATUS_ERROR: Color = Color::from_rgb(248.0 / 255.0, 113.0 / 255.0, 113.0 / 255.0); // #F87171

    // Variant A Key Binding badge category accents (ui-spec.md §1.2)
    pub const BADGE_COMBO: Color = Color::from_rgb(167.0 / 255.0, 139.0 / 255.0, 250.0 / 255.0); // #A78BFA
    pub const BADGE_MEDIA: Color = Color::from_rgb(56.0 / 255.0, 189.0 / 255.0, 248.0 / 255.0); // #38BDF8
    pub const BADGE_MOUSE: Color = Color::from_rgb(45.0 / 255.0, 212.0 / 255.0, 191.0 / 255.0); // #2DD4BF
}

pub use palette::{
    AG_BORDER, AG_BORDER_STRONG, AG_CARD, AG_ELEVATED, AG_HOVER, AG_INPUT, AG_ON_PRIMARY,
    AG_PRIMARY, AG_SHELL, AG_STAGE, AG_TEXT, AG_TEXT_MUTED, AG_TEXT_SOFT, BADGE_COMBO, BADGE_MEDIA,
    BADGE_MOUSE, STATUS_ERROR, STATUS_SYNCED, STATUS_WARN,
};

pub const FONT_UI: Font = Font::with_name("Inter");
pub const FONT_UI_MEDIUM: Font = Font {
    weight: font::Weight::Medium,
    ..Font::with_name("Inter")
};
pub const FONT_UI_SEMIBOLD: Font = Font {
    weight: font::Weight::Semibold,
    ..Font::with_name("Inter")
};
pub const FONT_MONO: Font = Font::with_name("Spline Sans Mono");

pub fn hailstorm_theme() -> Theme {
    Theme::custom(
        "hailstorm-antigravity".to_string(),
        theme::Palette {
            background: AG_SHELL,
            text: AG_TEXT,
            primary: AG_PRIMARY,
            success: STATUS_SYNCED,
            warning: STATUS_WARN,
            danger: STATUS_ERROR,
        },
    )
}

pub fn shell_container(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(AG_SHELL.into()),
        text_color: Some(AG_TEXT),
        ..Default::default()
    }
}

pub fn stage_panel(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(AG_STAGE.into()),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 16.0.into(),
        },
        ..Default::default()
    }
}

pub fn inspector_panel(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(AG_CARD.into()),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 16.0.into(),
        },
        ..Default::default()
    }
}

pub fn card_container(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(AG_CARD.into()),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 12.0.into(),
        },
        ..Default::default()
    }
}

pub fn inspector_card_container(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(AG_INPUT.into()),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

pub fn pill_container(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(AG_CARD.into()),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 7.0.into(),
        },
        ..Default::default()
    }
}

const fn with_alpha(color: Color, a: f32) -> Color {
    Color { a, ..color }
}

pub fn error_banner_container(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(with_alpha(STATUS_ERROR, 0.12).into()),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

pub fn warning_banner_container(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(with_alpha(STATUS_WARN, 0.12).into()),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

pub fn success_banner_container(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(with_alpha(STATUS_SYNCED, 0.12).into()),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

pub fn warn_banner_container(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(with_alpha(STATUS_WARN, 0.10).into()),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

pub fn recessed_card_container(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(AG_INPUT.into()),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

/// Level-3 borderless sub-card nested inside a `#08080A` card (`#131316` fill, `r=8`).
pub fn nested_card_container(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(AG_CARD.into()),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

pub fn sidebar_menu_card(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(AG_CARD.into()),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

pub fn settings_well(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(AG_CARD.into()),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 6.0.into(),
        },
        ..Default::default()
    }
}

pub fn udev_ok_card(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(with_alpha(STATUS_SYNCED, 0.10).into()),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

pub fn modal_backdrop(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(with_alpha(AG_STAGE, 0.78).into()),
        ..Default::default()
    }
}

pub fn modal_card(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(AG_CARD.into()),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 12.0.into(),
        },
        shadow: Shadow {
            color: with_alpha(Color::BLACK, 0.72),
            offset: Vector::new(0.0, 12.0),
            blur_radius: 28.0,
        },
        ..Default::default()
    }
}

pub fn trigger_chip_container(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(with_alpha(STATUS_WARN, 0.14).into()),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 4.0.into(),
        },
        ..Default::default()
    }
}

pub fn recording_bar_container(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(with_alpha(STATUS_ERROR, 0.08).into()),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

/// Borderless recessed fill for the Macro Mouse Capture Box (idle, hovered, pressed).
pub fn mouse_capture_fill(hovered: bool, pressed: bool) -> Color {
    if pressed {
        with_alpha(STATUS_WARN, 0.24)
    } else if hovered {
        with_alpha(STATUS_ERROR, 0.18)
    } else {
        AG_INPUT
    }
}

fn tonal_danger_button(
    disabled_bg: Color,
    enabled: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = if !enabled {
            with_alpha(disabled_bg, 0.50)
        } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
            with_alpha(STATUS_ERROR, 0.24)
        } else {
            with_alpha(STATUS_ERROR, 0.14)
        };
        button::Style {
            background: Some(bg.into()),
            text_color: if enabled { STATUS_ERROR } else { AG_TEXT_MUTED },
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 6.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

pub fn danger_button(enabled: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    tonal_danger_button(AG_INPUT, enabled)
}

/// Level-3 borderless danger button nested inside a `#08080A` card.
pub fn nested_danger_button(enabled: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    tonal_danger_button(AG_ELEVATED, enabled)
}

fn tonal_capture_button(
    idle_bg: Color,
    disabled_bg: Color,
    capturing: bool,
    disabled: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = if capturing {
            with_alpha(BADGE_MEDIA, 0.18)
        } else if disabled {
            with_alpha(disabled_bg, 0.50)
        } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
            AG_HOVER
        } else {
            idle_bg
        };
        button::Style {
            background: Some(bg.into()),
            text_color: if capturing {
                BADGE_MEDIA
            } else if disabled {
                AG_TEXT_MUTED
            } else {
                AG_TEXT
            },
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 6.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

pub fn capture_button(
    capturing: bool,
    disabled: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    tonal_capture_button(AG_INPUT, AG_INPUT, capturing, disabled)
}

/// Level-3 borderless capture button nested inside a `#08080A` card (`#1A1B20` idle).
pub fn nested_capture_button(
    capturing: bool,
    disabled: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    tonal_capture_button(AG_ELEVATED, AG_ELEVATED, capturing, disabled)
}
pub fn divider_rule(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(AG_HOVER.into()),
        ..Default::default()
    }
}

pub fn nav_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = if active {
            AG_ELEVATED
        } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
            AG_HOVER
        } else {
            Color::TRANSPARENT
        };
        let text_color = if active { AG_TEXT } else { AG_TEXT_MUTED };
        button::Style {
            background: Some(bg.into()),
            text_color,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

fn tonal_selectable_button(
    rest: Color,
    radius: f32,
    unselected_text: Color,
    selected: bool,
    disabled: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = if selected {
            AG_ELEVATED
        } else if disabled {
            with_alpha(rest, 0.50)
        } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
            AG_HOVER
        } else {
            rest
        };
        button::Style {
            background: Some(bg.into()),
            text_color: if disabled {
                AG_TEXT_MUTED
            } else if selected {
                AG_TEXT
            } else {
                unselected_text
            },
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: radius.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

pub fn effect_tile_button(
    selected: bool,
    disabled: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    tonal_selectable_button(AG_INPUT, 8.0, AG_TEXT_SOFT, selected, disabled)
}

/// Level-3 borderless selectable row/tile nested inside a `#08080A` card (`#131316` / `#1A1B20`).
pub fn nested_tile_button(
    selected: bool,
    disabled: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    tonal_selectable_button(AG_CARD, 8.0, AG_TEXT_SOFT, selected, disabled)
}

/// Level-3 borderless row/action button nested inside a `#08080A` card (`#131316` / `#1A1B20`).
pub fn nested_row_button(
    selected: bool,
    disabled: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    tonal_selectable_button(AG_CARD, 6.0, AG_TEXT, selected, disabled)
}

pub fn segmented_button(
    selected: bool,
    disabled: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    tonal_selectable_button(AG_INPUT, 6.0, AG_TEXT_MUTED, selected, disabled)
}

/// Level-3 borderless segmented button nested inside a `#08080A` card (`#131316` / `#1A1B20`).
pub fn nested_segmented_button(
    selected: bool,
    disabled: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    tonal_selectable_button(AG_CARD, 6.0, AG_TEXT_MUTED, selected, disabled)
}

pub fn swatch_button(
    color: Color,
    selected: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, _status| button::Style {
        background: Some(color.into()),
        text_color: Color::TRANSPARENT,
        border: Border {
            color: if selected {
                AG_PRIMARY
            } else {
                Color::TRANSPARENT
            },
            width: if selected { 2.0 } else { 0.0 },
            radius: 4.0.into(),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn primary_button(enabled: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = if !enabled {
            AG_ELEVATED
        } else if matches!(status, button::Status::Hovered) {
            palette::AG_PRIMARY_HOVER
        } else {
            AG_PRIMARY
        };
        button::Style {
            background: Some(bg.into()),
            text_color: if enabled {
                AG_ON_PRIMARY
            } else {
                AG_TEXT_MUTED
            },
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 6.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

fn tonal_button(rest: Color, enabled: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = if !enabled {
            with_alpha(rest, 0.50)
        } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
            AG_HOVER
        } else {
            rest
        };
        button::Style {
            background: Some(bg.into()),
            text_color: if enabled { AG_TEXT } else { AG_TEXT_MUTED },
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 6.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

/// Level-2 borderless button directly inside `#131316` Inspector, modal, or sidebar menu card.
pub fn secondary_button(enabled: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    tonal_button(AG_INPUT, enabled)
}

/// Level-3 borderless action button nested inside a `#08080A` card (`#1A1B20` rest, `#202127` hover).
pub fn nested_button(enabled: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    tonal_button(AG_ELEVATED, enabled)
}

/// Borderless button sitting directly on the `#0D0D10` sidebar (`#131316` rest, `#202127` hover).
pub fn sidebar_button(enabled: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    tonal_button(AG_CARD, enabled)
}

pub fn discrete_slider(_theme: &Theme, _status: slider::Status) -> slider::Style {
    slider::Style {
        rail: slider::Rail {
            backgrounds: (AG_TEXT.into(), AG_BORDER.into()),
            width: 3.0,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 9999.0.into(),
            },
        },
        handle: slider::Handle {
            shape: slider::HandleShape::Circle { radius: 6.0 },
            background: AG_TEXT.into(),
            border_width: 2.0,
            border_color: AG_INPUT,
        },
    }
}

pub fn pill_toggler(_theme: &Theme, status: toggler::Status) -> toggler::Style {
    let is_toggled = matches!(
        status,
        toggler::Status::Active { is_toggled: true }
            | toggler::Status::Hovered { is_toggled: true }
            | toggler::Status::Disabled { is_toggled: true }
    );
    toggler::Style {
        background: if is_toggled {
            AG_PRIMARY.into()
        } else {
            AG_ELEVATED.into()
        },
        background_border_width: 0.0,
        background_border_color: Color::TRANSPARENT,
        foreground: if is_toggled {
            AG_ON_PRIMARY.into()
        } else {
            AG_TEXT_MUTED.into()
        },
        foreground_border_width: 0.0,
        foreground_border_color: Color::TRANSPARENT,
        text_color: Some(AG_TEXT),
        border_radius: Some(9999.0.into()),
        padding_ratio: 0.15,
    }
}

fn tonal_text_input(
    background: Color,
    valid: bool,
) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_theme, status| {
        let (border_color, border_width) = if !valid {
            (STATUS_ERROR, 1.0)
        } else if matches!(status, text_input::Status::Focused { .. }) {
            (AG_BORDER_STRONG, 1.0)
        } else {
            (Color::TRANSPARENT, 0.0)
        };
        text_input::Style {
            background: background.into(),
            border: Border {
                color: border_color,
                width: border_width,
                radius: 6.0.into(),
            },
            icon: AG_TEXT_MUTED,
            placeholder: AG_TEXT_MUTED,
            value: AG_TEXT,
            selection: with_alpha(BADGE_MEDIA, 0.35),
        }
    }
}

/// Level-2 text input (`#08080A` fill), borderless at rest with red invalid / subtle focus ring.
pub fn hex_text_input(valid: bool) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    tonal_text_input(AG_INPUT, valid)
}

/// Level-3 text input nested inside a `#08080A` card (`#131316` fill), borderless at rest.
pub fn nested_text_input(valid: bool) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    tonal_text_input(AG_CARD, valid)
}

/// Shared borderless dark scrollbar (transparent rail, zero border, subtle hover thumb).
pub fn dark_scrollable(_theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let is_active = matches!(
        status,
        scrollable::Status::Hovered {
            is_vertical_scrollbar_hovered: true,
            ..
        } | scrollable::Status::Hovered {
            is_horizontal_scrollbar_hovered: true,
            ..
        } | scrollable::Status::Dragged {
            is_vertical_scrollbar_dragged: true,
            ..
        } | scrollable::Status::Dragged {
            is_horizontal_scrollbar_dragged: true,
            ..
        }
    );
    let scroller_color = if is_active {
        with_alpha(AG_TEXT_MUTED, 0.55)
    } else {
        with_alpha(AG_TEXT_MUTED, 0.28)
    };
    let rail = scrollable::Rail {
        background: None,
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 0.0.into(),
        },
        scroller: scrollable::Scroller {
            background: scroller_color.into(),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 4.0.into(),
            },
        },
    };
    scrollable::Style {
        container: container::Style::default(),
        vertical_rail: rail,
        horizontal_rail: rail,
        gap: None,
        auto_scroll: scrollable::AutoScroll {
            background: AG_CARD.into(),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
            icon: AG_TEXT_MUTED,
        },
    }
}
