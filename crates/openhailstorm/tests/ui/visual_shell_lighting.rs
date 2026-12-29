//! Headless `tiny-skia` pixel and layout-bounds tests for the unified obsidian panel,
//! floating Inspector shell, borderless theme foundation, header pills, Lighting screen,
//! shared HSV/Hex color picker, sidebar, and confirmation modals (`#44`, parent `#43`).

use iced::{Point, Rectangle};
use iced_test::selector::id as widget_id;
use openhailstorm::app::{Message, STAGE_CANVAS_ID, Screen};
use openhailstorm::color_picker::{ColorPickerEvent, HEX_INPUT_ID, SWATCH_IDS};
use openhailstorm::profiles::profile_menu_button_id;
use openhailstorm::theme::{
    AG_BORDER, AG_BORDER_STRONG, AG_CARD, AG_ELEVATED, AG_INPUT, AG_PRIMARY, AG_SHELL, AG_STAGE,
    AG_TEXT, STATUS_ERROR, STATUS_WARN,
};
use openhailstorm_core::domain::{ColorMode, LightingEffect, PRESET_COLORS};

use crate::ui::common::{
    DEFAULT_SIZE, MIN_SIZE, assert_no_border_color_along_rect, assert_pixel_rgb, capture_rgba,
    has_color_in_rect, inspector_rect, scroll_inspector, setup_connected_app_with_store,
    simulator_for_size,
};

#[test]
fn unified_obsidian_panel_wraps_stage_and_floating_inspector_on_all_screens() {
    let (_dir, mut app, _obs, _clock) = setup_connected_app_with_store(1000, |_| {});
    let screens = [
        Screen::Lighting,
        Screen::PerKeyRgb,
        Screen::KeyBindings,
        Screen::Macros,
        Screen::Settings,
    ];

    for size in [DEFAULT_SIZE, MIN_SIZE] {
        let obsidian = Rectangle::new(
            Point::new(268.0, 14.0),
            iced::Size::new(size.width - 268.0 - 14.0, size.height - 28.0),
        );
        let inspector = inspector_rect(size);

        for screen in screens {
            let _ = app.update(Message::SelectScreen(screen));
            let mut ui = simulator_for_size(&app, size);

            let stage_bounds = ui
                .find(widget_id(STAGE_CANVAS_ID))
                .expect("stage canvas present")
                .visible_bounds()
                .expect("stage canvas unclipped");
            assert!(
                stage_bounds.width > 200.0 && stage_bounds.height > 200.0,
                "{screen:?} at {size:?}: stage bounds too small: {stage_bounds:?}"
            );
            assert!(
                stage_bounds.x >= obsidian.x + 19.0
                    && stage_bounds.x + stage_bounds.width <= inspector.x - 19.0,
                "{screen:?} at {size:?}: stage {stage_bounds:?} should sit inside obsidian {obsidian:?} left of inspector {inspector:?}"
            );

            let img = capture_rgba(&mut ui);
            let ctx = format!("{screen:?} @ {}x{}", size.width, size.height);

            // Outer shell background (#0D0D10)
            assert_pixel_rgb(&img, Point::new(4.0, size.height * 0.5), AG_SHELL, 2, &ctx);
            assert_pixel_rgb(&img, Point::new(120.0, 6.0), AG_SHELL, 2, &ctx);

            // Obsidian panel (#050507) surrounds floating Inspector on all 4 sides
            assert_pixel_rgb(
                &img,
                Point::new(inspector.x + inspector.width * 0.5, 24.0),
                AG_STAGE,
                2,
                &format!("{ctx} top obsidian margin"),
            );
            assert_pixel_rgb(
                &img,
                Point::new(inspector.x + inspector.width * 0.5, size.height - 24.0),
                AG_STAGE,
                2,
                &format!("{ctx} bottom obsidian margin"),
            );
            assert_pixel_rgb(
                &img,
                Point::new(size.width - 24.0, size.height * 0.5),
                AG_STAGE,
                2,
                &format!("{ctx} right obsidian margin"),
            );
            assert_pixel_rgb(
                &img,
                Point::new(inspector.x - 10.0, size.height * 0.5),
                AG_STAGE,
                2,
                &format!("{ctx} gap left of floating inspector"),
            );

            // Floating Inspector surface (#131316) inside its 20px padding gutter
            assert_pixel_rgb(
                &img,
                Point::new(inspector.x + 10.0, size.height * 0.5),
                AG_CARD,
                2,
                &format!("{ctx} floating inspector left padding"),
            );
            assert_pixel_rgb(
                &img,
                Point::new(inspector.x + inspector.width - 10.0, size.height * 0.5),
                AG_CARD,
                2,
                &format!("{ctx} floating inspector right padding"),
            );
            assert_pixel_rgb(
                &img,
                Point::new(inspector.x + inspector.width * 0.5, inspector.y + 8.0),
                AG_CARD,
                2,
                &format!("{ctx} floating inspector top padding"),
            );
            assert_pixel_rgb(
                &img,
                Point::new(
                    inspector.x + inspector.width * 0.5,
                    inspector.y + inspector.height - 8.0,
                ),
                AG_CARD,
                2,
                &format!("{ctx} floating inspector bottom padding"),
            );

            // No 1px border strokes around obsidian panel or floating Inspector
            assert_no_border_color_along_rect(
                &img,
                obsidian,
                &[AG_BORDER, AG_BORDER_STRONG],
                4,
                &format!("{ctx} obsidian border"),
            );
            assert_no_border_color_along_rect(
                &img,
                inspector,
                &[AG_BORDER, AG_BORDER_STRONG],
                4,
                &format!("{ctx} inspector border"),
            );
        }
    }
}

#[test]
fn top_header_pills_are_borderless_and_split_profile_name() {
    let (_dir, mut app, _obs, _clock) = setup_connected_app_with_store(1000, |_| {});
    let _ = app.update(Message::SelectEffect(
        openhailstorm_core::domain::LightingEffect::Neon,
    ));

    for size in [DEFAULT_SIZE, MIN_SIZE] {
        let mut ui = simulator_for_size(&app, size);
        let ctx = format!("header @ {}x{}", size.width, size.height);
        let status_bounds = ui
            .find("Não verificado")
            .expect("sync state pill text present")
            .visible_bounds()
            .expect("sync state pill text visible");
        let hw_prefix_bounds = ui
            .find("65% ABNT2 · 69 teclas")
            .expect("split hardware prefix text present")
            .visible_bounds()
            .expect("hardware prefix visible");
        let stage_bounds = ui
            .find(widget_id(STAGE_CANVAS_ID))
            .expect("stage canvas")
            .visible_bounds()
            .expect("stage bounds");

        let img = capture_rgba(&mut ui);

        // Sync state label is tinted to match status dot (STATUS_WARN for Unverified)
        assert!(
            has_color_in_rect(&img, status_bounds, STATUS_WARN, 18),
            "{ctx}: expected STATUS_WARN tinted monospace text inside Sync State pill label {status_bounds:?}"
        );

        // Top-right hardware pill renders active Profile name in primary ink (#F2F2F4)
        let profile_name_region = Rectangle::new(
            Point::new(
                hw_prefix_bounds.x + hw_prefix_bounds.width,
                hw_prefix_bounds.y - 4.0,
            ),
            iced::Size::new(140.0, hw_prefix_bounds.height + 8.0),
        );
        assert!(
            has_color_in_rect(&img, profile_name_region, AG_TEXT, 18),
            "{ctx}: expected primary ink #F2F2F4 active Profile name in hardware pill {profile_name_region:?}"
        );

        // Both top header pills sit inside the #050507 top bar with #131316 fill and zero border strokes
        let status_pill_rect = Rectangle::new(
            Point::new(stage_bounds.x, status_bounds.y - 6.0),
            iced::Size::new(
                status_bounds.x + status_bounds.width + 12.0 - stage_bounds.x,
                status_bounds.height + 12.0,
            ),
        );
        assert_no_border_color_along_rect(
            &img,
            status_pill_rect,
            &[AG_BORDER, AG_BORDER_STRONG],
            4,
            &format!("{ctx} status pill border"),
        );

        let hw_pill_rect = Rectangle::new(
            Point::new(hw_prefix_bounds.x - 12.0, hw_prefix_bounds.y - 6.0),
            iced::Size::new(
                stage_bounds.x + stage_bounds.width - (hw_prefix_bounds.x - 12.0),
                hw_prefix_bounds.height + 12.0,
            ),
        );
        assert_no_border_color_along_rect(
            &img,
            hw_pill_rect,
            &[AG_BORDER, AG_BORDER_STRONG],
            4,
            &format!("{ctx} hardware pill border"),
        );
    }
}

#[test]
fn lighting_tiles_and_disabled_footer_use_borderless_tonal_levels() {
    for size in [DEFAULT_SIZE, MIN_SIZE] {
        let (_dir, mut app, _obs, _clock) = setup_connected_app_with_store(1000, |_| {});
        let ctx = format!("lighting @ {}x{}", size.width, size.height);
        let mut ui = simulator_for_size(&app, size);
        let unselected_bounds = ui
            .find("Estático")
            .expect("unselected tile")
            .visible_bounds()
            .expect("unselected visible");
        let breath_bounds = ui
            .find("Respiração")
            .expect("Respiração tile inside Inspector")
            .visible_bounds()
            .expect("Respiração visible");
        let discard_bounds = ui
            .find("Descartar")
            .expect("discard footer btn")
            .visible_bounds()
            .expect("discard visible");

        // Hover over disabled Discard — must produce zero hover color change
        let clean_img = capture_rgba(&mut ui);
        let discard_sample = Point::new(discard_bounds.x - 6.0, discard_bounds.y + 4.0);
        let before_hover = crate::ui::common::sample_rgba(&clean_img, discard_sample);

        ui.point_at(Point::new(
            discard_bounds.x + discard_bounds.width * 0.5,
            discard_bounds.y + discard_bounds.height * 0.5,
        ));
        let hovered_img = capture_rgba(&mut ui);
        let after_hover = crate::ui::common::sample_rgba(&hovered_img, discard_sample);
        assert_eq!(
            before_hover, after_hover,
            "{ctx}: disabled Discard button must not change fill on hover"
        );

        // Level-2 unselected tile fill (#08080A) inside #131316 Inspector, zero border
        let unselected_tile_rect = Rectangle::new(
            Point::new(unselected_bounds.x - 10.0, unselected_bounds.y - 8.0),
            iced::Size::new(158.0, unselected_bounds.height + 16.0),
        );
        assert_pixel_rgb(
            &clean_img,
            Point::new(unselected_bounds.x - 4.0, unselected_bounds.y + 4.0),
            AG_INPUT,
            2,
            &format!("{ctx} unselected effect tile Level-2 fill (#08080A)"),
        );
        assert_no_border_color_along_rect(
            &clean_img,
            unselected_tile_rect,
            &[AG_BORDER, AG_BORDER_STRONG],
            4,
            &format!("{ctx} unselected effect tile border"),
        );

        // Switch to Respiração (known Inspector bounds from `breath_bounds`):
        // Level-2 selected tile fill (#1A1B20), zero border; AND Discard becomes enabled (#08080A)
        drop(ui);
        let _ = app.update(Message::SelectEffect(LightingEffect::Breath));
        let mut dirty_ui = simulator_for_size(&app, size);
        let dirty_img = capture_rgba(&mut dirty_ui);

        let selected_tile_rect = Rectangle::new(
            Point::new(breath_bounds.x - 10.0, breath_bounds.y - 8.0),
            iced::Size::new(158.0, breath_bounds.height + 16.0),
        );
        assert_pixel_rgb(
            &dirty_img,
            Point::new(breath_bounds.x - 4.0, breath_bounds.y + 4.0),
            AG_ELEVATED,
            2,
            &format!("{ctx} selected effect tile fill (#1A1B20)"),
        );
        assert_no_border_color_along_rect(
            &dirty_img,
            selected_tile_rect,
            &[AG_BORDER, AG_BORDER_STRONG],
            4,
            &format!("{ctx} selected effect tile border"),
        );

        // Disabled Discard fill is dimmed #08080A (~50% over #131316 -> noticeably lighter than #08080A)
        // and clearly distinct from enabled Discard fill (#08080A)
        let enabled_discard = crate::ui::common::sample_rgba(&dirty_img, discard_sample);
        assert_pixel_rgb(
            &dirty_img,
            discard_sample,
            AG_INPUT,
            2,
            &format!("{ctx} enabled Discard fill (#08080A)"),
        );
        assert!(
            before_hover[0].abs_diff(enabled_discard[0]) >= 3,
            "{ctx}: disabled Discard ({before_hover:?}) must be visibly dimmed vs enabled Discard ({enabled_discard:?})"
        );
    }
}

#[test]
fn color_picker_and_swatches_preserve_three_level_tonal_contrast_and_stroke_exceptions() {
    for size in [DEFAULT_SIZE, MIN_SIZE] {
        let (_dir, mut app, _obs, _clock) = setup_connected_app_with_store(1000, |_| {});
        let _ = app.update(Message::SelectColorMode(ColorMode::Fixed));
        let _ = app.update(Message::ColorPicker(ColorPickerEvent::SelectPreset(
            PRESET_COLORS[1],
        )));
        let _ = app.update(Message::ColorPicker(ColorPickerEvent::ToggleExpanded));
        let ctx = format!("color-picker @ {}x{}", size.width, size.height);

        let mut ui = simulator_for_size(&app, size);
        // Scroll the Inspector body down so the expanded color picker and swatches are fully visible.
        scroll_inspector(&mut ui, size, -320.0);
        let hide_bounds = ui
            .find("Ocultar")
            .expect("expanded Hide button")
            .visible_bounds()
            .expect("Hide visible");
        let hex_bounds = ui
            .find(widget_id(HEX_INPUT_ID))
            .expect("HEX input")
            .visible_bounds()
            .expect("HEX visible");
        let active_swatch = ui
            .find(widget_id(SWATCH_IDS[1]))
            .expect("active swatch")
            .visible_bounds()
            .expect("active swatch visible");
        let inactive_swatch = ui
            .find(widget_id(SWATCH_IDS[0]))
            .expect("inactive swatch")
            .visible_bounds()
            .expect("inactive swatch visible");

        let valid_img = capture_rgba(&mut ui);

        // Summary row card is Level-2 (#08080A); nested Hide button is Level-3 (#1A1B20)
        assert_pixel_rgb(
            &valid_img,
            Point::new(hide_bounds.x - 16.0, hide_bounds.y + 4.0),
            AG_INPUT,
            2,
            &format!("{ctx} color picker summary row Level-2 (#08080A)"),
        );
        assert_pixel_rgb(
            &valid_img,
            Point::new(hide_bounds.x - 5.0, hide_bounds.y + 4.0),
            AG_ELEVATED,
            2,
            &format!("{ctx} color picker Hide button Level-3 (#1A1B20)"),
        );

        // Expanded card is Level-2 (#08080A); nested HEX input is Level-3 (#131316) and borderless at rest
        assert_pixel_rgb(
            &valid_img,
            Point::new(hex_bounds.x - 36.0, hex_bounds.y + 4.0),
            AG_INPUT,
            2,
            &format!("{ctx} color picker expanded card Level-2 (#08080A)"),
        );
        assert_pixel_rgb(
            &valid_img,
            Point::new(hex_bounds.x + 5.0, hex_bounds.y + 4.0),
            AG_CARD,
            2,
            &format!("{ctx} color picker HEX input Level-3 (#131316)"),
        );
        // Resting valid HEX input is borderless (keep sample clear of the right-edge dark scroller thumb)
        let hex_inner_edges = Rectangle::new(
            Point::new(hex_bounds.x, hex_bounds.y),
            iced::Size::new((hex_bounds.width - 8.0).max(10.0), hex_bounds.height),
        );
        assert_no_border_color_along_rect(
            &valid_img,
            hex_inner_edges,
            &[AG_BORDER, AG_BORDER_STRONG, STATUS_ERROR],
            4,
            &format!("{ctx} resting valid HEX input border"),
        );

        // Functional stroke exception #2: active swatch keeps 2px white ring; unselected has no border
        assert!(
            has_color_in_rect(
                &valid_img,
                Rectangle::new(
                    Point::new(active_swatch.x - 1.0, active_swatch.y - 1.0),
                    iced::Size::new(active_swatch.width + 2.0, 4.0),
                ),
                AG_PRIMARY,
                10,
            ),
            "{ctx}: active swatch must keep 2px white selection ring"
        );
        assert_no_border_color_along_rect(
            &valid_img,
            inactive_swatch,
            &[AG_BORDER, AG_BORDER_STRONG],
            4,
            &format!("{ctx} unselected swatch border"),
        );

        // SV square top edge (v = 1.0, white -> hue gradient) must have NO #26272D border hairline
        let sv_top_y = hide_bounds.y + hide_bounds.height + 5.0 + 8.0 + 10.0;
        let sv_top_strip = Rectangle::new(
            Point::new(hex_bounds.x, sv_top_y - 1.5),
            iced::Size::new(hex_bounds.width - 10.0, 4.0),
        );
        assert!(
            !has_color_in_rect(&valid_img, sv_top_strip, AG_BORDER, 4),
            "{ctx}: SV square top edge must not draw #26272D border hairline"
        );

        // Functional stroke exception #3: invalid HEX input shows 1px red border (#F87171)
        drop(ui);
        let _ = app.update(Message::ColorPicker(ColorPickerEvent::HexChanged(
            "ZZZZZZ".into(),
        )));
        let mut invalid_ui = simulator_for_size(&app, size);
        scroll_inspector(&mut invalid_ui, size, -320.0);
        let invalid_img = capture_rgba(&mut invalid_ui);
        let top_edge_strip = Rectangle::new(
            Point::new(hex_bounds.x + 8.0, hex_bounds.y - 2.0),
            iced::Size::new(hex_bounds.width - 16.0, 5.0),
        );
        assert!(
            has_color_in_rect(&invalid_img, top_edge_strip, STATUS_ERROR, 14),
            "{ctx}: invalid HEX input must show red #F87171 outline"
        );
    }
}

#[test]
fn sidebar_profile_controls_and_menu_use_borderless_tonal_contrast() {
    for size in [DEFAULT_SIZE, MIN_SIZE] {
        let (_dir, mut app, _obs, _clock) = setup_connected_app_with_store(1000, |_| {});
        let ctx = format!("sidebar @ {}x{}", size.width, size.height);
        let mut ui = simulator_for_size(&app, size);
        let new_bounds = ui
            .find("+ Novo")
            .expect("+ Novo button")
            .visible_bounds()
            .expect("+ Novo visible");
        let menu_btn_bounds = ui
            .find(widget_id(profile_menu_button_id(0)))
            .expect("profile menu button")
            .visible_bounds()
            .expect("profile menu button visible");
        let img = capture_rgba(&mut ui);

        // + Novo sits on #0D0D10 sidebar using #131316 (AG_CARD) fill with zero border
        assert_pixel_rgb(
            &img,
            Point::new(new_bounds.x - 3.0, new_bounds.y + 4.0),
            AG_CARD,
            2,
            &format!("{ctx} sidebar + Novo fill (#131316)"),
        );
        let new_rect = Rectangle::new(
            Point::new(new_bounds.x - 7.0, new_bounds.y - 4.0),
            iced::Size::new(new_bounds.width + 14.0, new_bounds.height + 8.0),
        );
        assert_no_border_color_along_rect(
            &img,
            new_rect,
            &[AG_BORDER, AG_BORDER_STRONG],
            4,
            &format!("{ctx} sidebar + Novo border"),
        );

        // Open profile ··· menu: outer menu card #131316, inner action buttons #08080A, zero borders
        drop(ui);
        let active_id = app.draft().working().id;
        let _ = app.update(Message::Profile(
            openhailstorm::profiles::ProfileEvent::ToggleMenu(active_id),
        ));
        let mut menu_ui = simulator_for_size(&app, size);
        let rename_bounds = menu_ui
            .find("Renomear")
            .expect("Renomear button inside open menu")
            .visible_bounds()
            .expect("Renomear visible");
        let menu_img = capture_rgba(&mut menu_ui);

        // Outer menu card gutter padding is #131316
        assert_pixel_rgb(
            &menu_img,
            Point::new(
                menu_btn_bounds.x + menu_btn_bounds.width - 3.0,
                rename_bounds.y + 4.0,
            ),
            AG_CARD,
            2,
            &format!("{ctx} open profile menu card fill (#131316)"),
        );
        // Rename action button inside menu is #08080A (button has 8px left padding)
        assert_pixel_rgb(
            &menu_img,
            Point::new(rename_bounds.x - 4.0, rename_bounds.y + 4.0),
            AG_INPUT,
            2,
            &format!("{ctx} profile menu action button fill (#08080A)"),
        );
    }
}

#[test]
fn confirmation_modal_is_borderless_with_soft_drop_shadow() {
    let (_dir, mut app, _obs, _clock) = setup_connected_app_with_store(1000, |store| {
        let _ = store.create_profile("Gaming");
    });
    let gaming_id = app
        .profiles()
        .iter()
        .find(|p| p.name == "Gaming")
        .expect("Gaming profile")
        .id;
    let _ = app.update(Message::SelectEffect(LightingEffect::Neon));
    let _ = app.update(Message::Profile(
        openhailstorm::profiles::ProfileEvent::Select(gaming_id),
    ));
    assert!(app.is_profile_switch_modal_open());

    for size in [DEFAULT_SIZE, MIN_SIZE] {
        // Capture scene WITHOUT modal so we can compare the exact shadowed pixel vs unshadowed backdrop.
        let (_bdir, mut base_app, _bobs, _bclock) = setup_connected_app_with_store(1000, |store| {
            let _ = store.create_profile("Gaming");
        });
        let _ = base_app.update(Message::SelectEffect(LightingEffect::Neon));
        let mut base_ui = simulator_for_size(&base_app, size);
        let base_img = capture_rgba(&mut base_ui);
        drop(base_ui);

        let mut ui = simulator_for_size(&app, size);
        let cancel_bounds = ui
            .find("Cancelar")
            .expect("modal Cancelar button")
            .visible_bounds()
            .expect("Cancelar visible");
        let img = capture_rgba(&mut ui);
        let ctx = format!("modal @ {}x{}", size.width, size.height);

        // Modal card outer bounds: fixed inner 440 + padding 22*2 = 484 wide, centered horizontally.
        let modal_x = (size.width - 484.0) * 0.5;
        let modal_bottom = cancel_bounds.y + cancel_bounds.height + 9.0 + 22.0;

        // Card surface is Level-1 (#131316)
        assert_pixel_rgb(
            &img,
            Point::new(modal_x + 12.0, cancel_bounds.y + 4.0),
            AG_CARD,
            2,
            &format!("{ctx} card fill (#131316)"),
        );

        // No 1px border stroke along left/right/bottom edges of modal card
        let modal_check_rect = Rectangle::new(
            Point::new(modal_x, cancel_bounds.y - 40.0),
            iced::Size::new(484.0, modal_bottom - (cancel_bounds.y - 40.0)),
        );
        assert_no_border_color_along_rect(
            &img,
            modal_check_rect,
            &[AG_BORDER, AG_BORDER_STRONG],
            4,
            &format!("{ctx} border"),
        );

        // Soft drop shadow directly below modal card is strictly darker than the unshadowed
        // backdrop (`0.78 * AG_STAGE + 0.22 * scene`) at the exact same pixel.
        let sample_pt = Point::new(size.width * 0.5, modal_bottom + 8.0);
        let shadow_px = crate::ui::common::sample_rgba(&img, sample_pt);
        let scene_px = crate::ui::common::sample_rgba(&base_img, sample_pt);
        let unshadowed_backdrop = [
            (0.22 * f32::from(scene_px[0]) + 0.78 * 5.0).round() as u8,
            (0.22 * f32::from(scene_px[1]) + 0.78 * 5.0).round() as u8,
            (0.22 * f32::from(scene_px[2]) + 0.78 * 7.0).round() as u8,
            255,
        ];
        let lum = |px: [u8; 4]| u16::from(px[0]) + u16::from(px[1]) + u16::from(px[2]);
        assert!(
            lum(shadow_px) < lum(unshadowed_backdrop),
            "{ctx}: expected modal drop shadow ({shadow_px:?}) darker than unshadowed backdrop ({unshadowed_backdrop:?}, scene={scene_px:?})"
        );
    }
}
