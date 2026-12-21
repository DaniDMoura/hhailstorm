use hhailstorm::assets::{FONT_INTER_BYTES, FONT_MONO_BYTES};
use hhailstorm::color_picker::{
    ColorPickerEvent, ColorPickerLabels, ColorPickerState, HsvColor, parse_hex_color, view,
};
use hhailstorm::theme::FONT_UI;
use hhailstorm_core::domain::{PRESET_COLORS, RgbColor};
use iced::{Settings, Size};
use iced_test::Simulator;

fn test_settings() -> Settings {
    Settings {
        default_font: FONT_UI,
        fonts: vec![FONT_INTER_BYTES.into(), FONT_MONO_BYTES.into()],
        ..Settings::default()
    }
}

#[test]
fn hsv_rgb_conversion_matches_known_colors_and_roundtrips() {
    let cases = [
        (RgbColor::new(255, 0, 0), (0.0, 1.0, 1.0)),
        (RgbColor::new(0, 255, 0), (120.0, 1.0, 1.0)),
        (RgbColor::new(0, 0, 255), (240.0, 1.0, 1.0)),
        (RgbColor::new(255, 255, 0), (60.0, 1.0, 1.0)),
        (RgbColor::new(0, 255, 255), (180.0, 1.0, 1.0)),
        (RgbColor::new(255, 0, 255), (300.0, 1.0, 1.0)),
        (RgbColor::new(255, 255, 255), (0.0, 0.0, 1.0)),
        (RgbColor::new(0, 0, 0), (0.0, 0.0, 0.0)),
    ];

    for (rgb, (eh, es, ev)) in cases {
        let hsv = HsvColor::from_rgb(rgb);
        assert!(
            (hsv.h - eh).abs() < 0.5 && (hsv.s - es).abs() < 0.01 && (hsv.v - ev).abs() < 0.01,
            "RGB {rgb} converted to unexpected HSV {hsv:?}, expected ({eh}, {es}, {ev})"
        );
        assert_eq!(hsv.to_rgb(), rgb);
    }

    // All 6 curated preset swatches must round-trip losslessly
    for &preset in &PRESET_COLORS {
        let hsv = HsvColor::from_rgb(preset);
        assert_eq!(
            hsv.to_rgb(),
            preset,
            "preset {preset} failed HSV round-trip"
        );
    }
}

#[test]
fn hex_validation_accepts_valid_forms_and_rejects_malformed_inputs() {
    assert_eq!(
        parse_hex_color("#38BDF8"),
        Some(RgbColor::new(0x38, 0xBD, 0xF8))
    );
    assert_eq!(
        parse_hex_color("  #a855f7 "),
        Some(RgbColor::new(0xA8, 0x55, 0xF7))
    );
    assert_eq!(
        parse_hex_color("f43f5e"),
        Some(RgbColor::new(0xF4, 0x3F, 0x5E))
    );
    assert_eq!(parse_hex_color("#FFF"), None);
    assert_eq!(parse_hex_color("#GGGGGG"), None);
    assert_eq!(parse_hex_color("#1234567"), None);
    assert_eq!(parse_hex_color(""), None);
    assert_eq!(parse_hex_color("#12345"), None);
}

#[test]
fn color_picker_state_preserves_hue_on_grayscale_validates_hex_and_collapses_on_escape() {
    let mut state = ColorPickerState::new(RgbColor::new(0x38, 0xBD, 0xF8), false);
    assert!(!state.is_expanded());
    assert_eq!(state.hex_input(), "#38BDF8");
    assert!(state.is_hex_valid());

    // Toggle open
    assert_eq!(state.update(ColorPickerEvent::ToggleExpanded), None);
    assert!(state.is_expanded());

    // Set hue to 200°, drag SV to pure white (s=0, v=1) — hue must stay 200°
    let _ = state.update(ColorPickerEvent::SetHue(200.0));
    let white = state.update(ColorPickerEvent::SetSv { s: 0.0, v: 1.0 });
    assert_eq!(white, Some(RgbColor::new(255, 255, 255)));
    assert!((state.hsv().h - 200.0).abs() < 0.01);

    // Invalid partial hex does NOT emit a color change and marks invalid
    assert_eq!(
        state.update(ColorPickerEvent::HexChanged("#12Z".to_string())),
        None
    );
    assert!(!state.is_hex_valid());
    assert_eq!(state.color(), RgbColor::new(255, 255, 255));

    // Valid hex emits the parsed RGB and updates state
    let parsed = state.update(ColorPickerEvent::HexChanged("ff8800".to_string()));
    assert_eq!(parsed, Some(RgbColor::new(0xFF, 0x88, 0x00)));
    assert!(state.is_hex_valid());

    // Leave partial invalid text, then Collapse (Esc) resets hex text to current valid color
    let _ = state.update(ColorPickerEvent::HexChanged("#abc".to_string()));
    assert!(!state.is_hex_valid());
    assert!(state.collapse());
    assert!(!state.is_expanded());
    assert!(state.is_hex_valid());
    assert_eq!(state.hex_input(), "#FF8800");
}

#[test]
fn simulator_renders_collapsed_and_expanded_color_picker_inline() {
    let labels = ColorPickerLabels {
        edit: "Alterar",
        hide: "Ocultar",
        hex_placeholder: "#RRGGBB",
    };

    let mut state = ColorPickerState::new(PRESET_COLORS[1], false);
    let size = Size::new(360.0, 420.0);

    // Collapsed view displays hex readout and "Alterar" toggle
    {
        let mut ui = Simulator::with_size(
            test_settings(),
            size,
            view(&state, PRESET_COLORS[1], labels, false),
        );
        assert!(ui.find("#38BDF8").is_ok());
        assert!(ui.find("Alterar").is_ok());
        ui.click("Alterar").unwrap();
        let msgs: Vec<ColorPickerEvent> = ui.into_messages().collect();
        assert!(msgs.contains(&ColorPickerEvent::ToggleExpanded));
    }

    state.update(ColorPickerEvent::ToggleExpanded);
    assert!(state.is_expanded());

    // Expanded view displays "Ocultar" and renders SV square + Hue bar + Hex input + 6 swatches
    {
        let mut ui = Simulator::with_size(
            test_settings(),
            size,
            view(&state, PRESET_COLORS[1], labels, false),
        );
        assert!(ui.find("Ocultar").is_ok());
        assert!(ui.find("#38BDF8").is_ok());
    }
}
