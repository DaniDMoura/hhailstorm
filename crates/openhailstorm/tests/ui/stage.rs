use iced::keyboard::{self, Modifiers};
use iced::mouse;
use iced::widget::{Canvas, image};
use iced::{Color, Event, Fill, Point, Rectangle, Size};
use iced_test::Simulator;
use openhailstorm::assets::STAGE_PHOTO_PNG;
use openhailstorm::stage::{
    BadgeCategory, KEY_SHAPES, KeyBadge, KeyOverlay, KeyShape, PHOTO_ASPECT, StageCanvas,
    StageEvent, StageInteractionMode, StageSelection, StageTransform, key_shape, preview_colors,
    zone_arrows, zone_modifiers, zone_numbers, zone_wasd,
};
use openhailstorm_core::domain::{ColorMode, Lighting, LightingEffect, RgbColor};
use openhailstorm_core::matrix::{PHYSICAL_KEY_COUNT, PHYSICAL_KEYS, PhysicalKey};

use super::common::{click_at, drag_across, test_settings};

#[test]
fn all_69_physical_keys_map_bijectively_to_normalized_hitboxes() {
    assert_eq!(KEY_SHAPES.len(), PHYSICAL_KEY_COUNT);

    let bounds = Rectangle::new(Point::ORIGIN, Size::new(1000.0, 620.0));
    let tf = StageTransform::fit(bounds);

    let mut iso_enter_count = 0;
    for meta in &PHYSICAL_KEYS {
        let shape = key_shape(meta.key);
        let br = shape.bounding_rect();
        assert!(
            br.x0 >= 0.0 && br.x1 <= 1.0 && br.y0 >= 0.0 && br.y1 <= 1.0,
            "key {:?} bounding rect out of 0..1 range: {:?}",
            meta.key,
            br
        );
        assert!(br.width() > 0.0 && br.height() > 0.0);

        if shape.is_iso_enter() {
            iso_enter_count += 1;
            assert_eq!(meta.key, PhysicalKey::Enter);
            assert_eq!((meta.row, meta.col), (3, 14));
        }

        // Badge anchor center must hit this exact PhysicalKey
        let (cx, cy) = shape.badge_rect().center();
        let local = tf.to_local(cx, cy);
        assert_eq!(
            tf.hit_test(local),
            Some(meta.key),
            "key {:?} center ({cx}, {cy}) did not hit itself",
            meta.key
        );
    }
    assert_eq!(iso_enter_count, 1);
}

#[test]
fn iso_enter_hit_testing_handles_top_lobe_bottom_lobe_and_left_notch() {
    let KeyShape::IsoEnter {
        poly,
        top_rect,
        bot_rect,
    } = key_shape(PhysicalKey::Enter)
    else {
        panic!("PhysicalKey::Enter must be KeyShape::IsoEnter");
    };
    assert_eq!(poly.len(), 6);

    let tf = StageTransform::fit(Rectangle::new(Point::ORIGIN, Size::new(1200.0, 700.0)));

    // Inside top-left overhanging lobe of ISO Enter
    let top_left = tf.to_local(top_rect.x0 + 0.004, (top_rect.y0 + top_rect.y1) * 0.5);
    assert_eq!(tf.hit_test(top_left), Some(PhysicalKey::Enter));

    // Inside bottom lobe of ISO Enter
    let bottom_mid = tf.to_local(
        (bot_rect.x0 + bot_rect.x1) * 0.5,
        (bot_rect.y0 + bot_rect.y1) * 0.5,
    );
    assert_eq!(tf.hit_test(bottom_mid), Some(PhysicalKey::Enter));

    // Inside the L-notch gap (below top_rect's left edge, left of bot_rect.x0, right of RightBracket)
    let notch_gap_x = (0.814338 + bot_rect.x0) * 0.5;
    let notch_y = (bot_rect.y0 + bot_rect.y1) * 0.5;
    let notch_local = tf.to_local(notch_gap_x, notch_y);
    assert_eq!(
        tf.hit_test(notch_local),
        None,
        "point inside ISO Enter notch gap must not hit Enter"
    );

    // Adjacent key RightBracket (']') sits right inside the L-notch area
    let rb_center = key_shape(PhysicalKey::RightBracket).badge_rect().center();
    assert_eq!(
        tf.hit_test(tf.to_local(rb_center.0, rb_center.1)),
        Some(PhysicalKey::RightBracket)
    );
}

#[test]
fn stage_transform_preserves_aspect_uvs_and_roundtrip_across_resizes_and_hidpi() {
    let viewports = [
        Size::new(1360.0, 820.0),      // default desktop
        Size::new(1120.0, 680.0),      // minimum window
        Size::new(1920.0, 600.0),      // ultrawide
        Size::new(540.0, 900.0),       // narrow/tall
        Size::new(1088.0, 656.0),      // 1.25x fractional HiDPI logical
        Size::new(906.6667, 546.6667), // 1.5x fractional HiDPI logical
        Size::new(777.1429, 468.5714), // 1.75x fractional HiDPI logical
    ];

    for size in viewports {
        let bounds = Rectangle::new(Point::ORIGIN, size);
        let tf = StageTransform::fit(bounds);
        let aspect = tf.photo_rect.width / tf.photo_rect.height;
        assert!(
            (aspect - PHOTO_ASPECT).abs() < 1e-3,
            "aspect mismatch for {size:?}: got {aspect}, expected {PHOTO_ASPECT}"
        );

        let uv = tf.photo_uv(size);
        assert!(uv[0] >= 0.0 && uv[1] >= 0.0);
        assert!(uv[0] + uv[2] <= 1.0001 && uv[1] + uv[3] <= 1.0001);

        // Round-trip Esc and Space centers
        for key in [PhysicalKey::Esc, PhysicalKey::Space, PhysicalKey::Enter] {
            let (nx, ny) = key_shape(key).badge_rect().center();
            let local = tf.to_local(nx, ny);
            let (rt_x, rt_y) = tf.to_norm(local);
            assert!((rt_x - nx).abs() < 1e-4 && (rt_y - ny).abs() < 1e-4);
            assert_eq!(tf.hit_test(local), Some(key));
        }
    }
}

#[test]
fn stage_selection_handles_single_click_shift_toggle_and_quick_zones() {
    let mut sel = StageSelection::new();
    assert!(sel.is_empty());

    sel.click(PhysicalKey::W, false);
    assert_eq!(sel.len(), 1);
    assert_eq!(sel.primary(), Some(PhysicalKey::W));

    // Shift+Click adds keys
    sel.click(PhysicalKey::A, true);
    sel.click(PhysicalKey::S, true);
    assert_eq!(sel.len(), 3);
    assert!(sel.contains(PhysicalKey::W));
    assert!(sel.contains(PhysicalKey::A));
    assert!(sel.contains(PhysicalKey::S));

    // Shift+Click on already-selected key toggles it off
    sel.click(PhysicalKey::A, true);
    assert_eq!(sel.len(), 2);
    assert!(!sel.contains(PhysicalKey::A));

    // Plain click replaces multi-selection
    sel.click(PhysicalKey::Enter, false);
    assert_eq!(sel.len(), 1);
    assert_eq!(sel.primary(), Some(PhysicalKey::Enter));

    // Verified Quick Zone counts from ui-spec.md §5 Screen 2
    assert_eq!(zone_wasd().len(), 4);
    assert_eq!(zone_arrows().len(), 4);
    assert_eq!(zone_numbers().len(), 12);
    assert_eq!(zone_modifiers().len(), 13);
}

#[test]
fn preview_colors_covers_all_15_effects_brightness_zero_and_per_key_unlit() {
    let base_rgb = RgbColor::new(0x38, 0xBD, 0xF8);

    // Brightness 0 => unlit photo for every effect
    let mut off = Lighting::factory_default();
    off.brightness = 0;
    let (colors, bright) = preview_colors(&off);
    assert_eq!(bright, 0.0);
    assert!(colors.iter().all(Option::is_none));

    // Static => uniform base color, and #000000 renders unlit None
    let mut static_l = Lighting::factory_default();
    static_l.effect = LightingEffect::Static;
    static_l.color = base_rgb;
    static_l.brightness = 4;
    let (colors, bright) = preview_colors(&static_l);
    assert!((bright - 1.0).abs() < 1e-5);
    assert!(
        colors
            .iter()
            .all(|c| *c == Some(Color::from_rgb8(0x38, 0xBD, 0xF8)))
    );

    static_l.color = RgbColor::new(0, 0, 0);
    let (black_static, _) = preview_colors(&static_l);
    assert!(
        black_static.iter().all(Option::is_none),
        "#000000 in Static mode must render unlit white keycaps"
    );

    // All 13 animated effects: Fixed => uniform color, Rainbow => horizontal gradient
    for effect in LightingEffect::ALL {
        if !effect.supports_color_mode() {
            continue;
        }
        let mut fixed = Lighting::factory_default();
        fixed.effect = effect;
        fixed.color_mode = ColorMode::Fixed;
        fixed.color = base_rgb;
        let (fixed_colors, _) = preview_colors(&fixed);
        assert!(
            fixed_colors
                .iter()
                .all(|c| *c == Some(Color::from_rgb8(0x38, 0xBD, 0xF8))),
            "effect {effect:?} in Fixed mode must render uniform wash"
        );

        let mut rainbow = Lighting::factory_default();
        rainbow.effect = effect;
        rainbow.color_mode = ColorMode::Rainbow;
        let (rainbow_colors, _) = preview_colors(&rainbow);
        assert!(rainbow_colors.iter().all(Option::is_some));
        assert_ne!(
            rainbow_colors[PhysicalKey::Esc.index()],
            rainbow_colors[PhysicalKey::Del.index()],
            "effect {effect:?} in Rainbow mode must vary across keyboard width"
        );
    }

    // Custom => renders Per-Key Map and treats #000000 as unlit None
    let mut custom = Lighting::factory_default();
    custom.effect = LightingEffect::Custom;
    custom
        .per_key
        .0
        .insert(PhysicalKey::W, RgbColor::new(0xFF, 0x00, 0x80));
    custom
        .per_key
        .0
        .insert(PhysicalKey::A, RgbColor::new(0x00, 0x00, 0x00));
    let (custom_colors, _) = preview_colors(&custom);
    assert_eq!(
        custom_colors[PhysicalKey::W.index()],
        Some(Color::from_rgb8(0xFF, 0x00, 0x80))
    );
    assert_eq!(custom_colors[PhysicalKey::A.index()], None);
    assert_eq!(custom_colors[PhysicalKey::Esc.index()], None);
}

#[test]
fn simulator_stage_canvas_renders_variant_a_badges_and_handles_shift_click_selection() {
    let photo = image::Handle::from_bytes(STAGE_PHOTO_PNG);
    let mut overlays: [KeyOverlay; PHYSICAL_KEY_COUNT] = std::array::from_fn(|_| KeyOverlay::None);
    overlays[PhysicalKey::CapsLock.index()] = KeyOverlay::Badge(KeyBadge {
        category: BadgeCategory::Fn,
        short_label: "FN".to_string(),
        dimmed: false,
    });
    overlays[PhysicalKey::A.index()] = KeyOverlay::Badge(KeyBadge {
        category: BadgeCategory::Media,
        short_label: "Play".to_string(),
        dimmed: false,
    });
    overlays[PhysicalKey::S.index()] = KeyOverlay::Badge(KeyBadge {
        category: BadgeCategory::Mouse,
        short_label: "LMB".to_string(),
        dimmed: false,
    });
    overlays[PhysicalKey::D.index()] = KeyOverlay::Badge(KeyBadge {
        category: BadgeCategory::Macro,
        short_label: "M1".to_string(),
        dimmed: true,
    });
    overlays[PhysicalKey::Num1.index()] = KeyOverlay::LockedFn { legend: "F1" };

    let size = Size::new(1000.0, 560.0);
    let tf = StageTransform::fit(Rectangle::new(Point::ORIGIN, size));
    let mut selection = StageSelection::new();
    let colors = [Some(Color::from_rgb8(0x38, 0xBD, 0xF8)); PHYSICAL_KEY_COUNT];

    let w_pt = {
        let (nx, ny) = key_shape(PhysicalKey::W).badge_rect().center();
        tf.to_local(nx, ny)
    };
    let enter_pt = {
        let (nx, ny) = key_shape(PhysicalKey::Enter).badge_rect().center();
        tf.to_local(nx, ny)
    };

    let mut ui = Simulator::with_size(
        test_settings(),
        size,
        Canvas::new(StageCanvas {
            photo_handle: Some(&photo),
            colors,
            brightness: 0.75,
            mode: StageInteractionMode::Select,
            hovered: Some(PhysicalKey::W),
            selected: selection.keys(),
            overlays: &overlays,
        })
        .width(Fill)
        .height(Fill),
    );
    click_at(&mut ui, mouse::Button::Left, w_pt);
    ui.simulate([Event::Keyboard(keyboard::Event::ModifiersChanged(
        Modifiers::SHIFT,
    ))]);
    click_at(&mut ui, mouse::Button::Left, enter_pt);

    for ev in ui.into_messages() {
        if let StageEvent::KeyClicked {
            key,
            shift,
            right_button: false,
        } = ev
        {
            selection.click(key, shift);
        }
    }

    assert_eq!(selection.len(), 2);
    assert!(selection.contains(PhysicalKey::W));
    assert!(selection.contains(PhysicalKey::Enter));

    // Re-render with both selected keys on tiny-skia to ensure full draw path succeeds
    let _ui2 = Simulator::with_size(
        test_settings(),
        size,
        Canvas::new(StageCanvas {
            photo_handle: Some(&photo),
            colors,
            brightness: 0.75,
            mode: StageInteractionMode::Select,
            hovered: Some(PhysicalKey::W),
            selected: selection.keys(),
            overlays: &overlays,
        })
        .width(Fill)
        .height(Fill),
    );
}

#[test]
fn simulator_stage_canvas_supports_paint_drag_and_right_drag_erase_callbacks() {
    let photo = image::Handle::from_bytes(STAGE_PHOTO_PNG);
    let overlays: [KeyOverlay; PHYSICAL_KEY_COUNT] = std::array::from_fn(|_| KeyOverlay::None);
    let selection = StageSelection::new();
    let colors = [None; PHYSICAL_KEY_COUNT];
    let size = Size::new(1000.0, 560.0);
    let tf = StageTransform::fit(Rectangle::new(Point::ORIGIN, size));

    let q_pt = {
        let (nx, ny) = key_shape(PhysicalKey::Q).badge_rect().center();
        tf.to_local(nx, ny)
    };
    let w_pt = {
        let (nx, ny) = key_shape(PhysicalKey::W).badge_rect().center();
        tf.to_local(nx, ny)
    };
    let e_pt = {
        let (nx, ny) = key_shape(PhysicalKey::E).badge_rect().center();
        tf.to_local(nx, ny)
    };

    let mut ui = Simulator::with_size(
        test_settings(),
        size,
        Canvas::new(StageCanvas {
            photo_handle: Some(&photo),
            colors,
            brightness: 0.75,
            mode: StageInteractionMode::PaintDrag,
            hovered: None,
            selected: selection.keys(),
            overlays: &overlays,
        })
        .width(Fill)
        .height(Fill),
    );

    drag_across(&mut ui, mouse::Button::Left, &[q_pt, w_pt, e_pt]);
    drag_across(&mut ui, mouse::Button::Right, &[e_pt, w_pt]);

    let events: Vec<StageEvent> = ui.into_messages().collect();
    assert!(events.contains(&StageEvent::KeyClicked {
        key: PhysicalKey::Q,
        shift: false,
        right_button: false,
    }));
    assert!(events.contains(&StageEvent::DragKey {
        key: PhysicalKey::W,
        erase: false,
    }));
    assert!(events.contains(&StageEvent::DragKey {
        key: PhysicalKey::E,
        erase: false,
    }));
    assert!(events.contains(&StageEvent::KeyClicked {
        key: PhysicalKey::E,
        shift: false,
        right_button: true,
    }));
    assert!(events.contains(&StageEvent::DragKey {
        key: PhysicalKey::W,
        erase: true,
    }));
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, StageEvent::DragEnded))
            .count(),
        2
    );

    // Eyedropper mode samples on left-click without starting a left-drag, still erases on right-drag,
    // and emits BackgroundClicked when clicking empty backdrop
    let mut ui_eye = Simulator::with_size(
        test_settings(),
        size,
        Canvas::new(StageCanvas {
            photo_handle: Some(&photo),
            colors,
            brightness: 0.75,
            mode: StageInteractionMode::Eyedropper,
            hovered: None,
            selected: selection.keys(),
            overlays: &overlays,
        })
        .width(Fill)
        .height(Fill),
    );
    drag_across(&mut ui_eye, mouse::Button::Left, &[q_pt, w_pt]);
    drag_across(&mut ui_eye, mouse::Button::Right, &[w_pt, e_pt]);
    click_at(&mut ui_eye, mouse::Button::Left, Point::new(5.0, 5.0));

    let eye_events: Vec<StageEvent> = ui_eye.into_messages().collect();
    assert!(eye_events.contains(&StageEvent::KeyClicked {
        key: PhysicalKey::Q,
        shift: false,
        right_button: false,
    }));
    assert!(
        !eye_events
            .iter()
            .any(|e| matches!(e, StageEvent::DragKey { erase: false, .. })),
        "eyedropper left-drag must not emit paint DragKey events"
    );
    assert!(eye_events.contains(&StageEvent::DragKey {
        key: PhysicalKey::E,
        erase: true,
    }));
    assert!(eye_events.contains(&StageEvent::BackgroundClicked));
}

#[test]
fn wgpu_gamma_correction_is_enabled_to_avoid_linear_fp16_swapchain_washout() {
    // Rust 1.88 Clippy flags `assert!(CONST)` even inside const items, while
    // Rust 1.99 Clippy accepts `const { assert!(...) }`.
    #[allow(clippy::assertions_on_constants)]
    const _: () = assert!(
        iced::advanced::graphics::color::GAMMA_CORRECTION,
        "iced `web-colors` must stay disabled so iced_wgpu selects an sRGB swapchain instead of linear Rgba16Float (EXTENDED_SRGB_LINEAR_EXT) on Wayland Vulkan"
    );
}

#[test]
fn stage_canvas_cached_redraw_matches_initial_snapshot_on_tiny_skia() {
    let photo = image::Handle::from_bytes(STAGE_PHOTO_PNG);
    let mut overlays = std::array::from_fn(|_| KeyOverlay::None);
    overlays[PhysicalKey::CapsLock.index()] = KeyOverlay::Badge(KeyBadge {
        category: BadgeCategory::Fn,
        short_label: "FN".to_string(),
        dimmed: false,
    });
    let mut selection = StageSelection::new();
    selection.click(PhysicalKey::W, false);
    let colors = [Some(Color::from_rgb8(0x38, 0xBD, 0xF8)); PHYSICAL_KEY_COUNT];
    let size = Size::new(800.0, 500.0);
    let theme = openhailstorm::theme::hailstorm_theme();

    let mut ui = Simulator::with_size(
        test_settings(),
        size,
        Canvas::new(StageCanvas {
            photo_handle: Some(&photo),
            colors,
            brightness: 0.75,
            mode: StageInteractionMode::Select,
            hovered: Some(PhysicalKey::A),
            selected: selection.keys(),
            overlays: &overlays,
        })
        .width(Fill)
        .height(Fill),
    );

    let dir = tempfile::TempDir::new().expect("temp dir");
    let snap_path = dir.path().join("stage_cached.png");
    let first = ui.snapshot(&theme).expect("initial snapshot");
    assert!(
        first
            .matches_image(&snap_path)
            .expect("save initial snapshot")
    );
    let second = ui.snapshot(&theme).expect("cached redraw snapshot");
    assert!(
        second
            .matches_image(&snap_path)
            .expect("compare cached snapshot"),
        "cached redraw snapshot must match initial snapshot identically"
    );
}
