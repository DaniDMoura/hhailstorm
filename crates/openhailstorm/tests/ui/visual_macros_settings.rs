//! Headless `tiny-skia` pixel and layout-bounds tests for borderless 3-level tonal styling
//! on the Macros and Settings screens (`#45`, parent `#43`).

use iced::{Color, Event, Point, Rectangle, mouse};
use iced_test::selector::id as widget_id;
use openhailstorm::app::{Message, Screen};
use openhailstorm::macros::MACRO_MOUSE_CAPTURE_ID;
use openhailstorm::settings::{
    SETTINGS_COPY_PATH_ID, SETTINGS_COPY_UDEV_ID, SETTINGS_LIVE_PREVIEW_ID, SETTINGS_RECHECK_ID,
};
use openhailstorm::theme::{
    AG_BORDER, AG_BORDER_STRONG, AG_CARD, AG_ELEVATED, AG_HOVER, AG_INPUT, STATUS_ERROR,
    STATUS_SYNCED, STATUS_WARN,
};
use openhailstorm_core::domain::{
    KeyBinding, Layer, Macro, MacroEvent, MacroInput, MacroMouseButton, PlaybackMode,
};
use openhailstorm_core::matrix::PhysicalKey;
use openhailstorm_hid::transport::HardwareConnection;
use openhailstorm_hid::worker::HardwareEvent;
use uuid::Uuid;

use crate::ui::common::{
    DEFAULT_SIZE, MIN_SIZE, assert_no_border_color_along_rect, capture_rgba, click_and_apply,
    color_to_rgb8, has_color_in_rect, inspector_rect, pixel_close, pump_until, sample_rgba,
    scroll_inspector, setup_connected_app_with_store, simulator_for_size,
};

fn build_macro_app() -> (
    tempfile::TempDir,
    openhailstorm::app::App,
    openhailstorm_hid::mock::MockObserver,
    openhailstorm_hid::mock::NoopClock,
) {
    let alpha = Macro {
        id: Uuid::new_v4(),
        name: "Alpha".to_string(),
        playback_mode: PlaybackMode::PlayOnce,
        events: vec![
            MacroEvent::key(0x04, true, 25),
            MacroEvent::key(0x04, false, 0),
        ],
    };
    let beta = Macro {
        id: Uuid::new_v4(),
        name: "Beta".to_string(),
        playback_mode: PlaybackMode::WhileHeld,
        events: vec![
            MacroEvent::key(0x05, true, 40),
            MacroEvent::key(0x05, false, 0),
        ],
    };
    let alpha_id = alpha.id;

    setup_connected_app_with_store(0x4501, move |store| {
        store.save_macro(alpha).unwrap();
        store.save_macro(beta).unwrap();
        let mut active = store.active_profile().clone();
        active
            .layers
            .set_binding(
                Layer::Base,
                PhysicalKey::PgUp,
                KeyBinding::Macro { macro_id: alpha_id },
            )
            .unwrap();
        store.save_profile(&active).unwrap();
    })
}

fn widget_bounds_or_panic(ui: &mut iced_test::Simulator<'_, Message>, label: &str) -> Rectangle {
    ui.find(label)
        .unwrap_or_else(|e| panic!("expected widget {label:?} to be visible: {e:?}"))
        .visible_bounds()
        .unwrap_or_else(|| panic!("expected widget {label:?} to be unclipped"))
}

fn assert_sample_around_rect_background(
    img: &image::RgbaImage,
    rect: Rectangle,
    expected: Color,
    tol: u8,
    label: &str,
) {
    // Sample left and right interior padding points (away from centered text glyphs).
    let mid_y = rect.y + rect.height * 0.5;
    let pt_left = Point::new(rect.x - 4.0, mid_y);
    let actual = sample_rgba(img, pt_left);
    let exp = color_to_rgb8(expected);
    assert!(
        pixel_close(actual, exp, tol),
        "{label} at logical ({:.1}, {:.1}): expected rgb{exp:?} (±{tol}), got rgba{actual:?}",
        pt_left.x,
        pt_left.y
    );
}

#[test]
fn macros_cards_rows_nested_controls_and_composer_use_three_level_tonal_contrast() {
    let (_dir, mut app, _obs, _clock) = build_macro_app();
    let _ = app.update(Message::SelectScreen(Screen::Macros));
    // Open the inline add-event composer so we verify Level-2 -> Level-3 -> Level-2 nesting too.
    click_and_apply(&mut app, "+ Adicionar evento");

    let forbidden_borders = [AG_BORDER, AG_BORDER_STRONG, STATUS_WARN];

    for size in [DEFAULT_SIZE, MIN_SIZE] {
        let mut ui = simulator_for_size(&app, size);
        let ctx = format!("Macros @ {}x{}", size.width, size.height);

        // Library row bounds inside Inspector (Alpha is selected directly above Renomear;
        // Beta is unselected and unique to the library list).
        let inspector_x = inspector_rect(size).x;
        let rename_bounds = widget_bounds_or_panic(&mut ui, "Renomear");
        let beta_bounds = widget_bounds_or_panic(&mut ui, "Beta");
        assert!(rename_bounds.x >= inspector_x);
        assert!(beta_bounds.x >= inspector_x);
        let assign_bounds = widget_bounds_or_panic(&mut ui, "Atribuir tecla");
        let base_bounds = widget_bounds_or_panic(&mut ui, "Base");
        let fn_bounds = widget_bounds_or_panic(&mut ui, "FN");
        let chip_bounds = widget_bounds_or_panic(&mut ui, "Base · PgUp");
        let add_btn_bounds = widget_bounds_or_panic(&mut ui, "+ Adicionar evento");

        let img = capture_rgba(&mut ui);

        // Selected library row (#1A1B20) directly above `Renomear`, vs unselected `Beta` (#131316)
        // inside the #08080A Macro Library card.
        let selected_row_pt = Point::new(inspector_x + 40.0, rename_bounds.y - 16.0);
        let selected_px = sample_rgba(&img, selected_row_pt);
        assert!(
            pixel_close(selected_px, color_to_rgb8(AG_ELEVATED), 3),
            "{ctx} selected library row fill at {selected_row_pt:?}: expected rgb{:?} (±3), got rgba{selected_px:?}",
            color_to_rgb8(AG_ELEVATED)
        );
        assert_sample_around_rect_background(
            &img,
            beta_bounds,
            AG_CARD,
            3,
            &format!("{ctx} unselected library row fill"),
        );

        // Inline action button (`Renomear`) sits at Level-3 (#1A1B20) inside #08080A card.
        assert_sample_around_rect_background(
            &img,
            rename_bounds,
            AG_ELEVATED,
            3,
            &format!("{ctx} inline Rename nested button fill"),
        );

        // Trigger card: `Base` (selected #1A1B20), `FN` (unselected #131316), `Atribuir tecla` (#1A1B20).
        assert_sample_around_rect_background(
            &img,
            base_bounds,
            AG_ELEVATED,
            3,
            &format!("{ctx} trigger Base selected button fill"),
        );
        assert_sample_around_rect_background(
            &img,
            fn_bounds,
            AG_CARD,
            3,
            &format!("{ctx} trigger FN unselected button fill"),
        );
        assert_sample_around_rect_background(
            &img,
            assign_bounds,
            AG_ELEVATED,
            3,
            &format!("{ctx} trigger Assign Key nested capture button fill"),
        );

        // Borderless trigger chip (no STATUS_WARN or AG_BORDER stroke along chip edge).
        let chip_outer = Rectangle::new(
            Point::new(chip_bounds.x - 6.0, chip_bounds.y - 4.0),
            iced::Size::new(chip_bounds.width + 42.0, chip_bounds.height + 8.0),
        );
        assert_no_border_color_along_rect(
            &img,
            chip_outer,
            &forbidden_borders,
            4,
            &format!("{ctx} trigger chip borderless"),
        );

        // Nested `+ Adicionar evento` button (#1A1B20) inside #08080A Event Sequence card.
        assert_sample_around_rect_background(
            &img,
            add_btn_bounds,
            AG_ELEVATED,
            3,
            &format!("{ctx} + Adicionar evento nested button fill"),
        );

        // Add-event composer card sits at #131316 inside the #08080A Event Sequence card.
        let composer_probe_rect = Rectangle::new(
            Point::new(
                inspector_x + 28.0,
                add_btn_bounds.y + add_btn_bounds.height + 10.0,
            ),
            iced::Size::new(320.0, 26.0),
        );
        assert!(
            has_color_in_rect(&img, composer_probe_rect, AG_CARD, 3),
            "{ctx} add-event composer should step up to #131316 inside #08080A Event Sequence card"
        );

        // No border strokes along the Macro Library, Trigger, or Event Sequence card left edges
        // or the Trigger card right edge (which contains no nested scrollbar).
        let trigger_card_rect = Rectangle::new(
            Point::new(inspector_x + 20.0, chip_bounds.y - 28.0),
            iced::Size::new(
                336.0,
                assign_bounds.y + assign_bounds.height + 10.0 - (chip_bounds.y - 28.0),
            ),
        );
        assert_no_border_color_along_rect(
            &img,
            trigger_card_rect,
            &[AG_BORDER, AG_BORDER_STRONG],
            3,
            &format!("{ctx} trigger card borderless"),
        );
        for &f in &[AG_BORDER, AG_BORDER_STRONG] {
            let target = color_to_rgb8(f);
            for y in (96..(size.height as i32 - 104)).step_by(4) {
                let pt = Point::new(inspector_x + 20.0, y as f32);
                let px = sample_rgba(&img, pt);
                assert!(
                    !pixel_close(px, target, 3),
                    "{ctx} card left edge has forbidden border rgb{target:?} at {pt:?}: got rgba{px:?}"
                );
            }
        }
    }

    app.hardware().shutdown();
}

#[test]
fn macro_mouse_capture_box_is_borderless_and_shifts_fill_on_hover_and_press() {
    let (_dir, mut app, _obs, _clock) = build_macro_app();
    let _ = app.update(Message::SelectScreen(Screen::Macros));
    click_and_apply(&mut app, "Gravar");
    assert!(app.macros().is_recording());

    let border_forbidden = [AG_BORDER, AG_BORDER_STRONG, STATUS_ERROR, STATUS_WARN];

    for size in [DEFAULT_SIZE, MIN_SIZE] {
        let mut ui = simulator_for_size(&app, size);
        let ctx = format!("MouseCapture @ {}x{}", size.width, size.height);
        let box_bounds = ui
            .find(widget_id(MACRO_MOUSE_CAPTURE_ID))
            .expect("mouse capture box visible while recording")
            .visible_bounds()
            .expect("mouse capture box unclipped");

        // Sample interior corner away from centered hint text.
        let fill_pt = Point::new(box_bounds.x + 12.0, box_bounds.y + 12.0);
        let center = Point::new(
            box_bounds.x + box_bounds.width * 0.5,
            box_bounds.y + box_bounds.height * 0.5,
        );

        // 1. Idle state: borderless recessed #08080A fill.
        let idle_img = capture_rgba(&mut ui);
        assert_no_border_color_along_rect(
            &idle_img,
            box_bounds,
            &border_forbidden,
            3,
            &format!("{ctx} idle borderless"),
        );
        let idle_px = sample_rgba(&idle_img, fill_pt);
        assert!(
            pixel_close(idle_px, color_to_rgb8(AG_INPUT), 3),
            "{ctx} idle fill expected #08080A, got rgba{idle_px:?}"
        );

        // 2. Hovered state: move pointer inside bounds -> fill shifts distinctly, still borderless.
        ui.point_at(center);
        ui.simulate([Event::Mouse(mouse::Event::CursorMoved { position: center })]);
        let hover_img = capture_rgba(&mut ui);
        assert_no_border_color_along_rect(
            &hover_img,
            box_bounds,
            &border_forbidden,
            3,
            &format!("{ctx} hover borderless"),
        );
        let hover_px = sample_rgba(&hover_img, fill_pt);
        assert!(
            !pixel_close(hover_px, [idle_px[0], idle_px[1], idle_px[2]], 8),
            "{ctx} hover fill {hover_px:?} must differ distinctly from idle fill {idle_px:?}"
        );

        // 3. Pressed state: hold Left button inside bounds -> fill shifts distinctly, still borderless.
        ui.simulate([Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Left,
        ))]);
        let press_img = capture_rgba(&mut ui);
        assert_no_border_color_along_rect(
            &press_img,
            box_bounds,
            &border_forbidden,
            3,
            &format!("{ctx} press borderless"),
        );
        let press_px = sample_rgba(&press_img, fill_pt);
        assert!(
            !pixel_close(press_px, [hover_px[0], hover_px[1], hover_px[2]], 8),
            "{ctx} press fill {press_px:?} must differ distinctly from hover fill {hover_px:?}"
        );
        assert!(
            !pixel_close(press_px, [idle_px[0], idle_px[1], idle_px[2]], 8),
            "{ctx} press fill {press_px:?} must differ distinctly from idle fill {idle_px:?}"
        );

        // 4. Release inside bounds -> captures Left press+release cleanly.
        ui.simulate([Event::Mouse(mouse::Event::ButtonReleased(
            mouse::Button::Left,
        ))]);
        // 5. Right and Middle clicks inside bounds also capture press+release events.
        for btn in [mouse::Button::Right, mouse::Button::Middle] {
            ui.point_at(center);
            ui.simulate([
                Event::Mouse(mouse::Event::ButtonPressed(btn)),
                Event::Mouse(mouse::Event::ButtonReleased(btn)),
            ]);
        }
        let msgs: Vec<Message> = ui.into_messages().collect();
        for msg in msgs {
            let _ = app.update(msg);
        }
    }

    // Outside click does not record a mouse event.
    let before = app.macros().working().unwrap().events.len();
    {
        let mut ui = simulator_for_size(&app, DEFAULT_SIZE);
        let box_bounds = ui
            .find(widget_id(MACRO_MOUSE_CAPTURE_ID))
            .unwrap()
            .visible_bounds()
            .unwrap();
        let outside = Point::new(box_bounds.x - 10.0, box_bounds.y - 10.0);
        ui.point_at(outside);
        ui.simulate([
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        ]);
        for msg in ui.into_messages() {
            let _ = app.update(msg);
        }
    }
    let events = &app.macros().working().unwrap().events;
    assert_eq!(events.len(), before);
    // Two iterations (1360x820 + 1120x680) appended Left/Right/Middle press+release (6 events each)
    // onto Alpha's 2 initial events.
    assert_eq!(events.len(), 14);
    for (idx, expected_btn) in [
        (2, MacroMouseButton::Left),
        (4, MacroMouseButton::Right),
        (6, MacroMouseButton::Middle),
    ] {
        assert_eq!(
            events[idx].input,
            MacroInput::Mouse {
                button: expected_btn
            }
        );
        assert!(events[idx].pressed);
        assert_eq!(
            events[idx + 1].input,
            MacroInput::Mouse {
                button: expected_btn
            }
        );
        assert!(!events[idx + 1].pressed);
    }

    app.hardware().shutdown();
}

fn assert_no_full_width_horizontal_rule(
    img: &image::RgbaImage,
    band: Rectangle,
    rule_color: Color,
    tol: u8,
    label: &str,
) {
    let target = color_to_rgb8(rule_color);
    let x_end = band.x + band.width;
    let total_steps = (band.width / 8.0) as usize;
    let y0 = band.y.round() as i32;
    let y1 = (band.y + band.height).round() as i32;
    for y in y0..=y1 {
        let mut hits = 0;
        let mut x = band.x;
        while x <= x_end {
            if pixel_close(sample_rgba(img, Point::new(x, y as f32)), target, tol) {
                hits += 1;
            }
            x += 8.0;
        }
        assert!(
            hits * 10 < total_steps * 8,
            "{label}: detected horizontal divider rule rgb{target:?} at y={y} ({hits}/{total_steps} samples)"
        );
    }
}

#[test]
fn settings_uses_level_three_contrast_no_section_dividers_and_borderless_udev_states() {
    let (dir, mut app, observer, _clock) = setup_connected_app_with_store(0x4502, |_| {});
    let _ = app.update(Message::SelectScreen(Screen::Settings));

    let config_path_str = dir.path().display().to_string();

    // 1. Connected state: borderless udev OK card, nested Re-check/Show buttons, no dividers,
    //    and borderless secondary cards (Live Preview, Language, Renderer, About).
    for size in [DEFAULT_SIZE, MIN_SIZE] {
        let mut ui = simulator_for_size(&app, size);
        let ctx = format!("Settings Connected @ {}x{}", size.width, size.height);
        let inspector_x = inspector_rect(size).x;

        let recheck_bounds = ui
            .find(widget_id(SETTINGS_RECHECK_ID))
            .unwrap()
            .visible_bounds()
            .unwrap();
        let show_bounds = widget_bounds_or_panic(&mut ui, "Mostrar regra udev");
        let prefs_bounds = widget_bounds_or_panic(&mut ui, "Preferências do App");
        let img = capture_rgba(&mut ui);

        assert_sample_around_rect_background(
            &img,
            recheck_bounds,
            AG_ELEVATED,
            3,
            &format!("{ctx} Re-check nested button fill"),
        );
        assert_sample_around_rect_background(
            &img,
            show_bounds,
            AG_ELEVATED,
            3,
            &format!("{ctx} Show udev nested button fill"),
        );

        // No 1px horizontal AG_HOVER divider line above `Preferências do App`.
        assert_no_full_width_horizontal_rule(
            &img,
            Rectangle::new(
                Point::new(inspector_x + 28.0, prefs_bounds.y - 36.0),
                iced::Size::new(304.0, 32.0),
            ),
            AG_HOVER,
            3,
            &format!("{ctx} no divider above App Preferences"),
        );

        // No STATUS_SYNCED outline around connected udev card.
        let udev_rect = Rectangle::new(
            Point::new(inspector_x + 20.0, recheck_bounds.y - 16.0),
            iced::Size::new(
                336.0,
                show_bounds.y + show_bounds.height + 16.0 - (recheck_bounds.y - 16.0),
            ),
        );
        assert_no_border_color_along_rect(
            &img,
            udev_rect,
            &[AG_BORDER, AG_BORDER_STRONG, STATUS_SYNCED],
            3,
            &format!("{ctx} connected udev card borderless"),
        );

        // Secondary cards: Live Preview, Language, Renderer, About (borderless #08080A / #1A1B20).
        scroll_inspector(&mut ui, size, -260.0);
        let live_preview_bounds = ui
            .find(widget_id(SETTINGS_LIVE_PREVIEW_ID))
            .expect("Live Preview toggle inside Inspector")
            .visible_bounds()
            .expect("Live Preview toggle visible");
        let pt_btn_bounds = widget_bounds_or_panic(&mut ui, "Português (BR)");
        let en_btn_bounds = widget_bounds_or_panic(&mut ui, "English (US)");
        let mid_img = capture_rgba(&mut ui);

        let live_preview_sample = Point::new(
            inspector_x + 26.0,
            live_preview_bounds.y + live_preview_bounds.height * 0.5,
        );
        assert!(
            pixel_close(
                sample_rgba(&mid_img, live_preview_sample),
                color_to_rgb8(AG_INPUT),
                3
            ),
            "{ctx} Live Preview card fill expected #08080A at {live_preview_sample:?}, got rgba{:?}",
            sample_rgba(&mid_img, live_preview_sample)
        );
        assert_no_border_color_along_rect(
            &mid_img,
            Rectangle::new(
                Point::new(inspector_x + 20.0, live_preview_bounds.y - 16.0),
                iced::Size::new(336.0, live_preview_bounds.height + 32.0),
            ),
            &[AG_BORDER, AG_BORDER_STRONG],
            3,
            &format!("{ctx} Live Preview card borderless"),
        );
        assert_sample_around_rect_background(
            &mid_img,
            pt_btn_bounds,
            AG_ELEVATED,
            3,
            &format!("{ctx} Language selected button fill (#1A1B20)"),
        );
        assert_sample_around_rect_background(
            &mid_img,
            en_btn_bounds,
            AG_INPUT,
            3,
            &format!("{ctx} Language unselected button fill (#08080A)"),
        );
        assert_no_border_color_along_rect(
            &mid_img,
            Rectangle::new(
                Point::new(inspector_x + 20.0, pt_btn_bounds.y - 8.0),
                iced::Size::new(336.0, pt_btn_bounds.height + 16.0),
            ),
            &[AG_BORDER, AG_BORDER_STRONG],
            3,
            &format!("{ctx} Language segmented buttons borderless"),
        );

        scroll_inspector(&mut ui, size, -500.0);
        let renderer_bounds = widget_bounds_or_panic(&mut ui, "tiny-skia (CPU fallback)");
        let about_bounds = widget_bounds_or_panic(&mut ui, "Sobre");
        let bot_img = capture_rgba(&mut ui);

        let renderer_card_rect = Rectangle::new(
            Point::new(inspector_x + 20.0, renderer_bounds.y - 12.0),
            iced::Size::new(336.0, renderer_bounds.height + 24.0),
        );
        assert_no_border_color_along_rect(
            &bot_img,
            renderer_card_rect,
            &[AG_BORDER, AG_BORDER_STRONG],
            3,
            &format!("{ctx} Renderer card borderless"),
        );
        let renderer_sample = Point::new(inspector_x + 26.0, renderer_bounds.y + 4.0);
        assert!(
            pixel_close(
                sample_rgba(&bot_img, renderer_sample),
                color_to_rgb8(AG_INPUT),
                3
            ),
            "{ctx} Renderer card fill expected #08080A, got rgba{:?}",
            sample_rgba(&bot_img, renderer_sample)
        );
        assert_sample_around_rect_background(
            &bot_img,
            about_bounds,
            AG_INPUT,
            3,
            &format!("{ctx} About card fill (#08080A)"),
        );
        assert_no_border_color_along_rect(
            &bot_img,
            Rectangle::new(
                Point::new(inspector_x + 20.0, about_bounds.y - 12.0),
                iced::Size::new(336.0, 140.0),
            ),
            &[AG_BORDER, AG_BORDER_STRONG],
            3,
            &format!("{ctx} About card borderless"),
        );
    }

    // 2. Disconnected state: nested Re-check/Copy Path buttons, #131316 path well,
    //    no divider above Maintenance, and disabled Factory Reset visibly distinct from #08080A.
    observer.set_disconnected();
    let _ = app.update(Message::RecheckHardware);
    pump_until(&mut app, |ev| {
        matches!(
            ev,
            HardwareEvent::ConnectionChanged(HardwareConnection::Disconnected)
        )
    });

    for size in [DEFAULT_SIZE, MIN_SIZE] {
        let mut ui = simulator_for_size(&app, size);
        let ctx = format!("Settings Disconnected @ {}x{}", size.width, size.height);
        let inspector_x = inspector_rect(size).x;

        // Top viewport: Re-check (#1A1B20) inside Disconnected #08080A udev card.
        let recheck_bounds = ui
            .find(widget_id(SETTINGS_RECHECK_ID))
            .unwrap()
            .visible_bounds()
            .unwrap();
        let top_img = capture_rgba(&mut ui);
        assert_sample_around_rect_background(
            &top_img,
            recheck_bounds,
            AG_ELEVATED,
            3,
            &format!("{ctx} Re-check nested button fill"),
        );

        // Scroll to bottom to inspect Config Directory well, Copy Path, divider absence, and disabled Factory Reset.
        scroll_inspector(&mut ui, size, -500.0);
        let copy_path_bounds = ui
            .find(widget_id(SETTINGS_COPY_PATH_ID))
            .unwrap()
            .visible_bounds()
            .unwrap();
        let path_bounds = widget_bounds_or_panic(&mut ui, config_path_str.as_str());
        let maint_bounds = widget_bounds_or_panic(&mut ui, "Manutenção & Sobre");
        let reset_bounds = widget_bounds_or_panic(&mut ui, "Reset de Fábrica");
        let bot_img = capture_rgba(&mut ui);

        assert_sample_around_rect_background(
            &bot_img,
            copy_path_bounds,
            AG_ELEVATED,
            3,
            &format!("{ctx} Copy Path nested button fill"),
        );
        assert_sample_around_rect_background(
            &bot_img,
            path_bounds,
            AG_CARD,
            3,
            &format!("{ctx} config path well fill"),
        );
        assert_no_full_width_horizontal_rule(
            &bot_img,
            Rectangle::new(
                Point::new(inspector_x + 28.0, maint_bounds.y - 36.0),
                iced::Size::new(304.0, 32.0),
            ),
            AG_HOVER,
            3,
            &format!("{ctx} no divider above Maintenance"),
        );

        // Disabled Factory Reset button fill must remain visibly distinct from its #08080A card.
        let reset_bg_pt = Point::new(
            reset_bounds.x - 4.0,
            reset_bounds.y + reset_bounds.height * 0.5,
        );
        let reset_px = sample_rgba(&bot_img, reset_bg_pt);
        assert!(
            !pixel_close(reset_px, color_to_rgb8(AG_INPUT), 3),
            "{ctx} disabled Factory Reset button fill at {reset_bg_pt:?} must not blend into #08080A card, got rgba{reset_px:?}"
        );
    }

    // 3. EACCES udev state: borderless error card, nested Re-check / Copy buttons, #131316 command well.
    observer.set_permission_denied("/dev/hidraw6");
    let _ = app.update(Message::RecheckHardware);
    pump_until(&mut app, |ev| {
        matches!(
            ev,
            HardwareEvent::ConnectionChanged(HardwareConnection::PermissionDenied(_))
        )
    });

    for size in [DEFAULT_SIZE, MIN_SIZE] {
        let mut ui = simulator_for_size(&app, size);
        let ctx = format!("Settings EACCES @ {}x{}", size.width, size.height);
        let inspector_x = inspector_rect(size).x;

        let recheck_bounds = ui
            .find(widget_id(SETTINGS_RECHECK_ID))
            .unwrap()
            .visible_bounds()
            .unwrap();
        let copy_udev_bounds = ui
            .find(widget_id(SETTINGS_COPY_UDEV_ID))
            .unwrap()
            .visible_bounds()
            .unwrap();
        let img = capture_rgba(&mut ui);

        assert_sample_around_rect_background(
            &img,
            recheck_bounds,
            AG_ELEVATED,
            3,
            &format!("{ctx} Re-check nested button fill"),
        );
        assert_sample_around_rect_background(
            &img,
            copy_udev_bounds,
            AG_ELEVATED,
            3,
            &format!("{ctx} Copy udev nested button fill"),
        );

        // Command well sits directly above Copy button at #131316.
        let cmd_well_probe = Rectangle::new(
            Point::new(inspector_x + 32.0, copy_udev_bounds.y - 38.0),
            iced::Size::new(300.0, 28.0),
        );
        assert!(
            has_color_in_rect(&img, cmd_well_probe, AG_CARD, 3),
            "{ctx} udev command well should render #131316"
        );

        let udev_rect = Rectangle::new(
            Point::new(inspector_x + 20.0, recheck_bounds.y - 16.0),
            iced::Size::new(
                336.0,
                copy_udev_bounds.y + copy_udev_bounds.height + 16.0 - (recheck_bounds.y - 16.0),
            ),
        );
        assert_no_border_color_along_rect(
            &img,
            udev_rect,
            &[AG_BORDER, AG_BORDER_STRONG, STATUS_ERROR],
            3,
            &format!("{ctx} EACCES udev card borderless"),
        );
    }

    app.hardware().shutdown();
}
