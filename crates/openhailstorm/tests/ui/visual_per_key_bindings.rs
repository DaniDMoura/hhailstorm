//! Headless `tiny-skia` pixel and layout-bounds tests for Per-Key RGB, Key Bindings,
//! and interactive Keyboard stage badges/strokes (`#46`, parent `#43`).

use iced::{Event, Point, Rectangle, Size, mouse};
use iced_test::selector::id as widget_id;
use openhailstorm::app::{Message, STAGE_CANVAS_ID, Screen};
use openhailstorm::color_picker::HEX_INPUT_ID;
use openhailstorm::key_bindings::{BindingCategoryTab, KEY_SEARCH_INPUT_ID, KeyBindingsEvent};
use openhailstorm::per_key::QuickZone;
use openhailstorm::stage::{StageEvent, StageTransform, key_shape};
use openhailstorm::theme::{
    AG_BORDER, AG_BORDER_STRONG, AG_CARD, AG_ELEVATED, AG_INPUT, BADGE_COMBO, BADGE_MEDIA,
    BADGE_MOUSE,
};
use openhailstorm_core::domain::{
    Layer, LightingEffect, Macro, MacroEvent, MediaAction, MouseAction, PlaybackMode,
};
use openhailstorm_core::matrix::PhysicalKey;
use uuid::Uuid;

use crate::ui::common::{
    DEFAULT_SIZE, MIN_SIZE, assert_no_border_color_along_rect, assert_pixel_rgb, capture_rgba,
    color_to_rgb8, has_color_in_rect, inspector_rect, pixel_close, sample_rgba, scroll_inspector,
    setup_connected_app_with_store, simulator_for_size, stage_key_point,
};

#[test]
fn per_key_rgb_selection_card_fill_all_and_expanded_picker_use_borderless_tonal_levels() {
    let (_dir, mut app, _obs, _clock) = setup_connected_app_with_store(1000, |_| {});
    let _ = app.update(Message::SelectEffect(LightingEffect::Custom));
    let _ = app.update(Message::SelectScreen(Screen::PerKeyRgb));
    let _ = app.update(Message::SelectQuickZone(QuickZone::Wasd));

    for size in [DEFAULT_SIZE, MIN_SIZE] {
        let mut ui = simulator_for_size(&app, size);
        let erase_bounds = ui
            .find("Borracha")
            .expect("Borracha tool button")
            .visible_bounds()
            .expect("Borracha visible");
        let inspector_x = inspector_rect(size).x;
        // Locate `Pintar` left of `Borracha` (avoids matching the bottom `Ferramenta` telemetry card).
        let paint_btn_rect = Rectangle::new(
            Point::new(inspector_x + 20.0, erase_bounds.y - 8.0),
            Size::new(108.0, erase_bounds.height + 16.0),
        );
        let arrows_bounds = ui
            .find("Setas")
            .expect("Setas quick zone")
            .visible_bounds()
            .expect("Setas visible");
        // Locate `WASD` left of `Setas` (avoids matching the bottom `Seleção` telemetry card).
        let wasd_sample = Point::new(inspector_x + 24.0, arrows_bounds.y + 4.0);
        let fill_all_bounds = ui
            .find("Aplicar em Tudo")
            .expect("Fill All button")
            .visible_bounds()
            .expect("Fill All visible");
        let hide_bounds = ui
            .find("Ocultar")
            .expect("expanded color picker Hide button")
            .visible_bounds()
            .expect("Hide visible");
        let img = capture_rgba(&mut ui);
        let ctx = format!("per-key @ {}x{}", size.width, size.height);

        // 3-way tool selector: selected (#1A1B20), unselected (#08080A), borderless
        assert_pixel_rgb(
            &img,
            Point::new(paint_btn_rect.x + 4.0, paint_btn_rect.y + 12.0),
            AG_ELEVATED,
            2,
            &format!("{ctx} selected Pintar fill (#1A1B20)"),
        );
        assert_pixel_rgb(
            &img,
            Point::new(erase_bounds.x - 4.0, erase_bounds.y + 4.0),
            AG_INPUT,
            2,
            &format!("{ctx} unselected Borracha fill (#08080A)"),
        );
        assert_no_border_color_along_rect(
            &img,
            paint_btn_rect,
            &[AG_BORDER, AG_BORDER_STRONG],
            4,
            &format!("{ctx} Pintar border"),
        );

        // Quick zones: selected WASD (#1A1B20), unselected Setas (#08080A), borderless
        assert_pixel_rgb(
            &img,
            wasd_sample,
            AG_ELEVATED,
            2,
            &format!("{ctx} selected WASD fill (#1A1B20)"),
        );
        assert_pixel_rgb(
            &img,
            Point::new(arrows_bounds.x - 5.0, arrows_bounds.y + 4.0),
            AG_INPUT,
            2,
            &format!("{ctx} unselected Setas fill (#08080A)"),
        );

        // Selection card (#08080A) with nested Fill All button (#1A1B20), borderless
        assert_pixel_rgb(
            &img,
            Point::new(fill_all_bounds.x - 18.0, fill_all_bounds.y + 4.0),
            AG_INPUT,
            2,
            &format!("{ctx} selection card Level-2 fill (#08080A)"),
        );
        assert_pixel_rgb(
            &img,
            Point::new(fill_all_bounds.x - 5.0, fill_all_bounds.y + 4.0),
            AG_ELEVATED,
            2,
            &format!("{ctx} Fill All Level-3 fill (#1A1B20)"),
        );
        let fill_all_rect = Rectangle::new(
            Point::new(fill_all_bounds.x - 10.0, fill_all_bounds.y - 6.0),
            Size::new(fill_all_bounds.width + 20.0, fill_all_bounds.height + 12.0),
        );
        assert_no_border_color_along_rect(
            &img,
            fill_all_rect,
            &[AG_BORDER, AG_BORDER_STRONG],
            4,
            &format!("{ctx} Fill All border"),
        );

        // Expanded color picker summary card (#08080A) and nested Hide button (#1A1B20)
        assert_pixel_rgb(
            &img,
            Point::new(hide_bounds.x - 16.0, hide_bounds.y + 4.0),
            AG_INPUT,
            2,
            &format!("{ctx} color picker summary Level-2 (#08080A)"),
        );
        assert_pixel_rgb(
            &img,
            Point::new(hide_bounds.x - 5.0, hide_bounds.y + 4.0),
            AG_ELEVATED,
            2,
            &format!("{ctx} color picker Hide Level-3 (#1A1B20)"),
        );

        // Scroll down to verify expanded HEX input (#131316) and borderless dark scrollbar
        scroll_inspector(&mut ui, size, -360.0);
        let hex_bounds = ui
            .find(widget_id(HEX_INPUT_ID))
            .expect("HEX input visible after scroll")
            .visible_bounds()
            .expect("HEX bounds");
        let scrolled_img = capture_rgba(&mut ui);
        assert_pixel_rgb(
            &scrolled_img,
            Point::new(hex_bounds.x + 6.0, hex_bounds.y + 4.0),
            AG_CARD,
            2,
            &format!("{ctx} HEX input Level-3 fill (#131316)"),
        );
        let hex_inner_rect = Rectangle::new(
            Point::new(hex_bounds.x, hex_bounds.y),
            Size::new((hex_bounds.width - 8.0).max(10.0), hex_bounds.height),
        );
        assert_no_border_color_along_rect(
            &scrolled_img,
            hex_inner_rect,
            &[AG_BORDER, AG_BORDER_STRONG],
            4,
            &format!("{ctx} HEX input border"),
        );

        // Verify Per-Key scrollable does NOT draw default iced light-gray rail/border
        // along the right edge of the Inspector body.
        let scrollbar_x = inspector_rect(size).x + 376.0 - 20.0 - 4.0;
        let rail_sample = sample_rgba(&scrolled_img, Point::new(scrollbar_x, size.height * 0.5));
        assert!(
            rail_sample[0] < 100 && rail_sample[1] < 100 && rail_sample[2] < 100,
            "{ctx}: expected dark borderless scrollbar rail/thumb at ({scrollbar_x:.1}, {:.1}), got rgba{rail_sample:?}",
            size.height * 0.5
        );

        // Sanity: stage canvas stays unclipped and renders selected WASD key point inside bounds.
        let stage_bounds = ui
            .find(widget_id(STAGE_CANVAS_ID))
            .expect("stage canvas")
            .visible_bounds()
            .expect("stage unclipped");
        let w_pt = stage_key_point(stage_bounds, PhysicalKey::W);
        assert!(stage_bounds.contains(w_pt));
    }
}

#[test]
fn key_bindings_dropdown_fn_card_and_macro_card_use_borderless_three_level_tonal_contrast() {
    let alpha = Macro {
        id: Uuid::new_v4(),
        name: "AlphaMacro".to_string(),
        playback_mode: PlaybackMode::PlayOnce,
        events: vec![
            MacroEvent::key(0x04, true, 15),
            MacroEvent::key(0x04, false, 0),
        ],
    };
    let beta = Macro {
        id: Uuid::new_v4(),
        name: "BetaMacro".to_string(),
        playback_mode: PlaybackMode::PlayOnce,
        events: vec![
            MacroEvent::key(0x05, true, 20),
            MacroEvent::key(0x05, false, 0),
        ],
    };
    let alpha_id = alpha.id;

    let (_dir, mut app, _obs, _clock) = setup_connected_app_with_store(1000, |store| {
        store.save_macro(alpha).unwrap();
        store.save_macro(beta).unwrap();
    });
    let _ = app.update(Message::SelectScreen(Screen::KeyBindings));
    let _ = app.update(Message::StageEvent(StageEvent::KeyClicked {
        key: PhysicalKey::W,
        shift: false,
        right_button: false,
    }));
    // Pick `A` (0x04) then open searchable key picker dropdown so we can verify
    // unselected (`0x05` / `B`) vs selected (`0x04` / `A`) result rows inside the `#08080A` card.
    let _ = app.update(Message::KeyBindings(KeyBindingsEvent::PickStandardUsage(
        0x04,
    )));
    let _ = app.update(Message::KeyBindings(KeyBindingsEvent::ToggleKeyDropdown));

    for size in [DEFAULT_SIZE, MIN_SIZE] {
        let mut ui = simulator_for_size(&app, size);
        let base_bounds = ui
            .find("Camada Base")
            .expect("Camada Base button")
            .visible_bounds()
            .expect("Camada Base visible");
        let fn_layer_bounds = ui
            .find("Camada FN")
            .expect("Camada FN button")
            .visible_bounds()
            .expect("Camada FN visible");
        let selected_hdr_bounds = ui
            .find("Tecla de Origem → Destino")
            .expect("selected key header")
            .visible_bounds()
            .expect("selected key header visible");
        let search_bounds = ui
            .find(widget_id(KEY_SEARCH_INPUT_ID))
            .expect("search input in dropdown")
            .visible_bounds()
            .expect("search input visible");
        let row_a_bounds = ui
            .find("0x04")
            .expect("selected A result row")
            .visible_bounds()
            .expect("0x04 visible");
        let row_b_bounds = ui
            .find("0x05")
            .expect("unselected B result row")
            .visible_bounds()
            .expect("0x05 visible");

        let img = capture_rgba(&mut ui);
        let ctx = format!("kb-dropdown @ {}x{}", size.width, size.height);

        // Layer switcher: Base selected (#1A1B20), FN unselected (#08080A), borderless
        assert_pixel_rgb(
            &img,
            Point::new(base_bounds.x - 4.0, base_bounds.y + 4.0),
            AG_ELEVATED,
            2,
            &format!("{ctx} Camada Base selected (#1A1B20)"),
        );
        assert_pixel_rgb(
            &img,
            Point::new(fn_layer_bounds.x - 4.0, fn_layer_bounds.y + 4.0),
            AG_INPUT,
            2,
            &format!("{ctx} Camada FN unselected (#08080A)"),
        );

        // Selected Physical Key card (#08080A), borderless
        assert_pixel_rgb(
            &img,
            Point::new(selected_hdr_bounds.x - 6.0, selected_hdr_bounds.y + 4.0),
            AG_INPUT,
            2,
            &format!("{ctx} selected key card (#08080A)"),
        );

        // Dropdown outer card (#08080A), nested search input (#131316, borderless at rest)
        assert_pixel_rgb(
            &img,
            Point::new(search_bounds.x - 4.0, search_bounds.y + 4.0),
            AG_INPUT,
            2,
            &format!("{ctx} dropdown card gutter (#08080A)"),
        );
        assert_pixel_rgb(
            &img,
            Point::new(search_bounds.x + 6.0, search_bounds.y + 4.0),
            AG_CARD,
            2,
            &format!("{ctx} dropdown search input Level-3 (#131316)"),
        );
        // Keep sample clear of the right-edge dark scroller thumb (same as visual_shell_lighting.rs).
        let search_inner_edges = Rectangle::new(
            Point::new(search_bounds.x, search_bounds.y),
            Size::new((search_bounds.width - 10.0).max(10.0), search_bounds.height),
        );
        assert_no_border_color_along_rect(
            &img,
            search_inner_edges,
            &[AG_BORDER, AG_BORDER_STRONG],
            4,
            &format!("{ctx} dropdown search input border"),
        );

        // Dropdown result rows: selected 0x04 (#1A1B20), unselected 0x05 (#131316), borderless
        assert_pixel_rgb(
            &img,
            Point::new(
                row_a_bounds.x + row_a_bounds.width + 4.0,
                row_a_bounds.y + 4.0,
            ),
            AG_ELEVATED,
            2,
            &format!("{ctx} selected dropdown row 0x04 (#1A1B20)"),
        );
        assert_pixel_rgb(
            &img,
            Point::new(
                row_b_bounds.x + row_b_bounds.width + 4.0,
                row_b_bounds.y + 4.0,
            ),
            AG_CARD,
            2,
            &format!("{ctx} unselected dropdown row 0x05 (#131316)"),
        );

        // Dropdown scrollable has no bright default rail/border along its right edge
        let dd_scroll_x = search_bounds.x + search_bounds.width - 3.0;
        let dd_scroll_y = row_a_bounds.y + 40.0;
        let dd_rail = sample_rgba(&img, Point::new(dd_scroll_x, dd_scroll_y));
        assert!(
            dd_rail[0] < 100 && dd_rail[1] < 100 && dd_rail[2] < 100,
            "{ctx}: expected dark borderless dropdown scrollbar at ({dd_scroll_x:.1}, {dd_scroll_y:.1}), got rgba{dd_rail:?}"
        );
    }

    // Fn category card (#08080A) with nested Assign Fn button: #131316 unselected, #1A1B20 selected
    let _ = app.update(Message::KeyBindings(KeyBindingsEvent::SelectCategory(
        BindingCategoryTab::Fn,
    )));
    for size in [DEFAULT_SIZE, MIN_SIZE] {
        let mut ui = simulator_for_size(&app, size);
        let fn_cta = ui
            .find("Atribuir Fn")
            .expect("Atribuir Fn button")
            .visible_bounds()
            .expect("Atribuir Fn visible");
        let img = capture_rgba(&mut ui);
        let ctx = format!("kb-fn-unselected @ {}x{}", size.width, size.height);
        assert_pixel_rgb(
            &img,
            Point::new(fn_cta.x - 10.0, fn_cta.y - 12.0),
            AG_INPUT,
            2,
            &format!("{ctx} Fn card (#08080A)"),
        );
        assert_pixel_rgb(
            &img,
            Point::new(fn_cta.x - 6.0, fn_cta.y + 4.0),
            AG_CARD,
            2,
            &format!("{ctx} Atribuir Fn unselected Level-3 (#131316)"),
        );
    }
    let _ = app.update(Message::KeyBindings(KeyBindingsEvent::AssignFn));
    for size in [DEFAULT_SIZE, MIN_SIZE] {
        let mut ui = simulator_for_size(&app, size);
        let fn_cta = ui
            .find("Atribuir Fn")
            .expect("Atribuir Fn button")
            .visible_bounds()
            .expect("Atribuir Fn visible");
        let img = capture_rgba(&mut ui);
        let ctx = format!("kb-fn-selected @ {}x{}", size.width, size.height);
        assert_pixel_rgb(
            &img,
            Point::new(fn_cta.x - 6.0, fn_cta.y + 4.0),
            AG_ELEVATED,
            2,
            &format!("{ctx} Atribuir Fn selected Level-3 (#1A1B20)"),
        );
    }

    // Macro category card (#08080A) with selected AlphaMacro (#1A1B20) & unselected BetaMacro (#131316)
    let _ = app.update(Message::KeyBindings(KeyBindingsEvent::SelectCategory(
        BindingCategoryTab::Macro,
    )));
    let _ = app.update(Message::KeyBindings(KeyBindingsEvent::PickMacro(alpha_id)));
    for size in [DEFAULT_SIZE, MIN_SIZE] {
        let mut ui = simulator_for_size(&app, size);
        let alpha_bounds = ui
            .find("AlphaMacro")
            .expect("AlphaMacro row")
            .visible_bounds()
            .expect("AlphaMacro visible");
        let beta_bounds = ui
            .find("BetaMacro")
            .expect("BetaMacro row")
            .visible_bounds()
            .expect("BetaMacro visible");
        let img = capture_rgba(&mut ui);
        let ctx = format!("kb-macro @ {}x{}", size.width, size.height);

        // Outer Macro card gutter (#08080A) around rows
        assert_pixel_rgb(
            &img,
            Point::new(alpha_bounds.x - 14.0, alpha_bounds.y + 4.0),
            AG_INPUT,
            2,
            &format!("{ctx} Macro card gutter (#08080A)"),
        );
        // Selected AlphaMacro row (#1A1B20)
        assert_pixel_rgb(
            &img,
            Point::new(alpha_bounds.x - 5.0, alpha_bounds.y + 4.0),
            AG_ELEVATED,
            2,
            &format!("{ctx} selected AlphaMacro (#1A1B20)"),
        );
        // Unselected BetaMacro row (#131316)
        assert_pixel_rgb(
            &img,
            Point::new(beta_bounds.x - 5.0, beta_bounds.y + 4.0),
            AG_CARD,
            2,
            &format!("{ctx} unselected BetaMacro (#131316)"),
        );
    }
}

fn variant_a_pill_rect(stage_bounds: Rectangle, key: PhysicalKey) -> Rectangle {
    let tf = StageTransform::fit(Rectangle::new(Point::ORIGIN, stage_bounds.size()));
    let kr = tf.rect_to_local(key_shape(key).badge_rect());
    let pad_x = (kr.width * 0.08).clamp(2.5, 6.0);
    let pill_w = (kr.width - pad_x * 2.0).max(16.0);
    let pill_h = (kr.height * 0.37).clamp(13.0, 22.0);
    Rectangle::new(
        Point::new(
            stage_bounds.x + kr.x + (kr.width - pill_w) * 0.5,
            stage_bounds.y + kr.y + kr.height - pill_h - 3.5,
        ),
        Size::new(pill_w, pill_h),
    )
}

fn has_ag_border_strong_top_edge(
    img: &image::RgbaImage,
    pill: Rectangle,
    x_fracs: &[f32],
    tol: u8,
) -> bool {
    let target = color_to_rgb8(AG_BORDER_STRONG);
    // Distinct from neutral gray anti-aliasing across keycap boundaries:
    // a real 1px AG_BORDER_STRONG (#35363F) stroke has cool blue-gray chroma (B - R >= 6).
    for &x_frac in x_fracs {
        let x = pill.x + pill.width * x_frac;
        for dy in [-0.5_f32, 0.0, 0.5] {
            let px = sample_rgba(img, Point::new(x, pill.y + dy));
            if pixel_close(px, target, tol) && px[2].saturating_sub(px[0]) >= 6 {
                return true;
            }
        }
    }
    false
}

fn fn_locked_pill_rect(stage_bounds: Rectangle, key: PhysicalKey) -> Rectangle {
    let tf = StageTransform::fit(Rectangle::new(Point::ORIGIN, stage_bounds.size()));
    let kr = tf.rect_to_local(key_shape(key).badge_rect());
    let pill_h = (kr.height * 0.30).clamp(11.0, 17.0);
    let pill_w = (kr.width * 0.80).clamp(18.0, 56.0);
    Rectangle::new(
        Point::new(
            stage_bounds.x + kr.x + (kr.width - pill_w) * 0.5,
            stage_bounds.y + kr.y + kr.height - pill_h - 3.5,
        ),
        Size::new(pill_w, pill_h),
    )
}

#[test]
fn stage_badges_and_fn_locked_chips_drop_border_while_hover_and_selection_keep_strokes() {
    let (_dir, mut app, _obs, _clock) = setup_connected_app_with_store(1000, |_| {});
    let _ = app.update(Message::SelectScreen(Screen::KeyBindings));

    // Create non-default Key Binding pills across 3 accent categories on Base Layer.
    let _ = app.update(Message::StageEvent(StageEvent::KeyClicked {
        key: PhysicalKey::Q,
        shift: false,
        right_button: false,
    }));
    let _ = app.update(Message::KeyBindings(KeyBindingsEvent::PickStandardUsage(
        0x14,
    )));
    let _ = app.update(Message::KeyBindings(KeyBindingsEvent::ToggleModifier(
        openhailstorm::key_bindings::ModifierSlot::Ctrl,
    )));

    let _ = app.update(Message::StageEvent(StageEvent::KeyClicked {
        key: PhysicalKey::E,
        shift: false,
        right_button: false,
    }));
    let _ = app.update(Message::KeyBindings(KeyBindingsEvent::PickMedia(
        MediaAction::PlayPause,
    )));

    let _ = app.update(Message::StageEvent(StageEvent::KeyClicked {
        key: PhysicalKey::R,
        shift: false,
        right_button: false,
    }));
    let _ = app.update(Message::KeyBindings(KeyBindingsEvent::PickMouse(
        MouseAction::WheelUp,
    )));

    // Select W so we verify its white selection outline while hovering A.
    let _ = app.update(Message::StageEvent(StageEvent::KeyClicked {
        key: PhysicalKey::W,
        shift: false,
        right_button: false,
    }));

    for size in [DEFAULT_SIZE, MIN_SIZE] {
        let mut ui = simulator_for_size(&app, size);
        let stage_bounds = ui
            .find(widget_id(STAGE_CANVAS_ID))
            .expect("stage canvas")
            .visible_bounds()
            .expect("stage unclipped");

        let base_img = capture_rgba(&mut ui);
        let ctx = format!("stage-base @ {}x{}", size.width, size.height);

        // Verify Variant A pills on Q (Combo), E (Media), R (Mouse) have NO AG_BORDER_STRONG
        // top/bottom stroke and DO retain their 2px colored left category accent bar.
        let overlays = app.stage_overlays();
        for (key, accent, name) in [
            (PhysicalKey::Q, BADGE_COMBO, "Combo Q"),
            (PhysicalKey::E, BADGE_MEDIA, "Media E"),
            (PhysicalKey::R, BADGE_MOUSE, "Mouse R"),
        ] {
            let ov = &overlays[key.index()];
            assert!(
                matches!(ov, openhailstorm::stage::KeyOverlay::Badge(_)),
                "{ctx} {name}: expected Badge overlay, got {ov:?}"
            );
            let pill = variant_a_pill_rect(stage_bounds, key);
            assert!(
                !has_ag_border_strong_top_edge(&base_img, pill, &[0.35, 0.5, 0.65, 0.8], 4),
                "{ctx} {name}: Variant A pill top edge must NOT draw AG_BORDER_STRONG (#35363F) stroke (pill={pill:?})"
            );

            let bar_rect = Rectangle::new(
                Point::new(pill.x + 1.0, pill.y + 3.0),
                Size::new(6.0, (pill.height - 6.0).max(4.0)),
            );
            assert!(
                has_color_in_rect(&base_img, bar_rect, accent, 24),
                "{ctx} {name}: Variant A pill must retain 2px left category accent bar in {bar_rect:?}"
            );
        }

        // Verify white selection outline on PhysicalKey::W remains crisp.
        let tf = StageTransform::fit(Rectangle::new(Point::ORIGIN, stage_bounds.size()));
        let w_rect = tf.rect_to_local(key_shape(PhysicalKey::W).badge_rect());
        let w_top_strip = Rectangle::new(
            Point::new(
                stage_bounds.x + w_rect.x + 6.0,
                stage_bounds.y + w_rect.y - 2.0,
            ),
            Size::new((w_rect.width - 12.0).max(8.0), 5.0),
        );
        assert!(
            has_color_in_rect(&base_img, w_top_strip, iced::Color::WHITE, 12),
            "{ctx}: selected PhysicalKey::W must keep crisp white outline along {w_top_strip:?}"
        );

        // Hover PhysicalKey::A via real pointer event, apply emitted messages, and verify hover stroke.
        let a_pt = stage_key_point(stage_bounds, PhysicalKey::A);
        ui.point_at(a_pt);
        ui.simulate([Event::Mouse(mouse::Event::CursorMoved { position: a_pt })]);
        let hover_msgs: Vec<Message> = ui.into_messages().collect();
        assert!(
            !hover_msgs.is_empty(),
            "{ctx}: expected StageEvent::HoverChanged from CursorMoved"
        );
        for msg in hover_msgs {
            let _ = app.update(msg);
        }
        let mut hover_ui = simulator_for_size(&app, size);
        let hover_img = capture_rgba(&mut hover_ui);
        drop(hover_ui);
        let a_rect = tf.rect_to_local(key_shape(PhysicalKey::A).badge_rect());
        let a_top_strip = Rectangle::new(
            Point::new(
                stage_bounds.x + a_rect.x + 6.0,
                stage_bounds.y + a_rect.y - 1.5,
            ),
            Size::new((a_rect.width - 12.0).max(8.0), 4.0),
        );
        let bright_pixels = |img: &image::RgbaImage| -> usize {
            let x0 = (a_top_strip.x * crate::ui::common::SNAPSHOT_SCALE).floor() as u32;
            let y0 = (a_top_strip.y * crate::ui::common::SNAPSHOT_SCALE).floor() as u32;
            let x1 = ((a_top_strip.x + a_top_strip.width) * crate::ui::common::SNAPSHOT_SCALE)
                .ceil() as u32;
            let y1 = ((a_top_strip.y + a_top_strip.height) * crate::ui::common::SNAPSHOT_SCALE)
                .ceil() as u32;
            let mut count = 0;
            for y in y0..y1 {
                for x in x0..x1 {
                    let px = img.get_pixel(x, y).0;
                    if px[0] > 180 && px[1] > 180 && px[2] > 180 {
                        count += 1;
                    }
                }
            }
            count
        };
        assert!(
            bright_pixels(&hover_img) > bright_pixels(&base_img),
            "{ctx}: hovering PhysicalKey::A must draw bright hover outline along {a_top_strip:?}"
        );
        let _ = app.update(Message::StageEvent(StageEvent::HoverChanged(None)));
    }

    // Switch to FN Layer, keep programmable key W selected with the key picker dropdown open,
    // and verify both the firmware-reserved lock chip on Num1 (borderless, obsidian fill) and
    // the open key picker dropdown (#131316 search input inside #08080A card) simultaneously.
    let _ = app.update(Message::KeyBindings(KeyBindingsEvent::SelectLayer(
        Layer::Fn,
    )));
    let _ = app.update(Message::StageEvent(StageEvent::KeyClicked {
        key: PhysicalKey::W,
        shift: false,
        right_button: false,
    }));
    let _ = app.update(Message::KeyBindings(KeyBindingsEvent::ToggleKeyDropdown));
    for size in [DEFAULT_SIZE, MIN_SIZE] {
        let mut ui = simulator_for_size(&app, size);
        let stage_bounds = ui
            .find(widget_id(STAGE_CANVAS_ID))
            .expect("stage canvas")
            .visible_bounds()
            .expect("stage unclipped");
        let search_bounds = ui
            .find(widget_id(KEY_SEARCH_INPUT_ID))
            .expect("open key picker search input on FN Layer")
            .visible_bounds()
            .expect("search input visible");
        let img = capture_rgba(&mut ui);
        let ctx = format!("stage-fn @ {}x{}", size.width, size.height);

        let pill = fn_locked_pill_rect(stage_bounds, PhysicalKey::Num1);
        assert!(
            !has_ag_border_strong_top_edge(&img, pill, &[0.3, 0.5, 0.7], 6),
            "{ctx}: FN locked chip on Num1 must NOT draw AG_BORDER_STRONG (#35363F) stroke (pill={pill:?})"
        );
        let inside = sample_rgba(&img, Point::new(pill.x + pill.width * 0.5, pill.y + 3.0));
        assert!(
            inside[0] < 60 && inside[1] < 60 && inside[2] < 65,
            "{ctx}: FN locked chip must keep semi-opaque obsidian fill, got rgba{inside:?}"
        );

        assert_pixel_rgb(
            &img,
            Point::new(search_bounds.x - 4.0, search_bounds.y + 4.0),
            AG_INPUT,
            2,
            &format!("{ctx} FN Layer open dropdown card gutter (#08080A)"),
        );
        assert_pixel_rgb(
            &img,
            Point::new(search_bounds.x + 6.0, search_bounds.y + 4.0),
            AG_CARD,
            2,
            &format!("{ctx} FN Layer open dropdown search input Level-3 (#131316)"),
        );
    }
}
