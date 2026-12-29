use iced::{Point, Rectangle, mouse};
use iced_test::selector::id as widget_id;
use openhailstorm::app::{App, Message, STAGE_CANVAS_ID, Screen, Shortcut};
use openhailstorm::per_key::{PerKeyTool, QuickZone};
use openhailstorm::stage::{StageEvent, StageTransform, key_shape, per_key_preview_colors};
use openhailstorm_core::domain::{LightingEffect, Locale, PRESET_COLORS, RgbColor, SyncState};
use openhailstorm_core::matrix::{PhysicalKey, UNUSED_SLOTS};
use openhailstorm_core::protocol::{LAYER_TOTAL_PACKETS, MACRO_TOTAL_PACKETS, Opcode};
use openhailstorm_core::storage::ProfileStore;
use openhailstorm_hid::mock::{MockHidTransport, MockHotplug, NoopClock};
use openhailstorm_hid::transport::HardwareConnection;
use openhailstorm_hid::worker::{HardwareEvent, HardwareWorker, LIVE_PREVIEW_DEBOUNCE};
use tempfile::TempDir;

use super::common::{
    click_and_apply, click_at, click_id_and_apply, drag_across, pump_until, simulator_for,
};

fn setup_connected_app() -> (
    TempDir,
    App,
    openhailstorm_hid::mock::MockObserver,
    NoopClock,
    openhailstorm_hid::mock::MockHotplugController,
) {
    let dir = TempDir::new().unwrap();
    let mut store = ProfileStore::open(dir.path()).unwrap();
    store.set_locale(Some(Locale::PtBr)).unwrap();

    let mock = MockHidTransport::connected_hailstorm("/dev/hidraw6");
    let observer = mock.observer();
    let clock = NoopClock::new(0x5151);
    let (hotplug, hp_ctrl) = MockHotplug::new();
    let handle = HardwareWorker::spawn(mock, clock.clone(), hotplug);

    let mut app = App::new(store, handle);
    pump_until(&mut app, |ev| {
        matches!(
            ev,
            HardwareEvent::ConnectionChanged(HardwareConnection::Connected(_))
        )
    });
    (dir, app, observer, clock, hp_ctrl)
}

fn stage_key_point(bounds: Rectangle, key: PhysicalKey) -> Point {
    let tf = StageTransform::fit(Rectangle::new(Point::ORIGIN, bounds.size()));
    let (nx, ny) = key_shape(key).badge_rect().center();
    let local = tf.to_local(nx, ny);
    Point::new(bounds.x + local.x, bounds.y + local.y)
}

#[test]
fn passive_inspection_does_not_mutate_draft_and_activate_button_switches_to_custom() {
    let (_dir, mut app, observer, _clock, _hp) = setup_connected_app();
    assert_eq!(app.draft().working().lighting.effect, LightingEffect::Wave);
    assert!(!app.draft().is_dirty());
    assert_eq!(observer.recorded_reports().len(), 2); // 0x0D + 0x0A only

    // Navigate to Screen 2 ("RGB per-key")
    click_and_apply(&mut app, "RGB per-key");
    assert_eq!(app.screen(), Screen::PerKeyRgb);
    assert!(
        !app.draft().is_dirty(),
        "passive inspection must never mutate Draft"
    );
    assert_eq!(app.draft().working().lighting.effect, LightingEffect::Wave);
    assert_eq!(
        observer.recorded_reports().len(),
        2,
        "passive inspection must not send USB writes"
    );
    assert!(
        app.is_per_key_color_picker_expanded(),
        "color picker is expanded by default on RGB per-key"
    );

    // Passive banner and Screen 2 inspector controls are visible
    {
        let mut ui = simulator_for(&app);
        assert!(
            ui.find("Efeito atual: Onda — pintar ativa Personalizado")
                .is_ok()
        );
        assert!(ui.find("Ativar Personalizado").is_ok());
        assert!(ui.find("Limpar").is_ok());
        assert!(ui.find("Pintar").is_ok());
        assert!(ui.find("Borracha").is_ok());
        assert!(ui.find("Conta-gotas").is_ok());
        assert!(ui.find("WASD").is_ok());
        assert!(ui.find("Setas").is_ok());
        assert!(ui.find("Números").is_ok());
        assert!(ui.find("Modificadores").is_ok());
        assert!(ui.find("Aplicar em Tudo").is_ok());
        assert!(ui.find("0 / 69").is_ok());
    }

    // Clicking "Ativar Personalizado" switches Draft to Custom and sends 0x09 + 0x07 Live Preview
    click_and_apply(&mut app, "Ativar Personalizado");
    assert_eq!(
        app.draft().working().lighting.effect,
        LightingEffect::Custom
    );
    assert!(app.draft().is_dirty());
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
    assert_eq!(observer.recorded_reports().len(), 2 + 9);

    // Passive banner disappears once Custom is active
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Ativar Personalizado").is_err());
    }

    // Discard restores Wave and sends immediate 0x07 revert preview
    click_and_apply(&mut app, "Descartar");
    assert!(!app.draft().is_dirty());
    assert_eq!(app.draft().working().lighting.effect, LightingEffect::Wave);
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
    let last = observer.recorded_reports().last().copied().unwrap();
    assert_eq!(last[1], Opcode::Lighting.wire_byte());
    assert_eq!(last[6], LightingEffect::Wave.wire_id());

    // First clear ("Limpar"), fill-all ("Aplicar em Tudo"), and erase each auto-activate Custom
    click_and_apply(&mut app, "Limpar");
    assert_eq!(
        app.draft().working().lighting.effect,
        LightingEffect::Custom
    );
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
    click_and_apply(&mut app, "Descartar");
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
    assert_eq!(app.draft().working().lighting.effect, LightingEffect::Wave);

    click_and_apply(&mut app, "Aplicar em Tudo");
    assert_eq!(
        app.draft().working().lighting.effect,
        LightingEffect::Custom
    );
    assert_eq!(app.draft().working().lighting.per_key.lit_count(), 69);
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
    click_and_apply(&mut app, "Descartar");
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
    assert_eq!(app.draft().working().lighting.effect, LightingEffect::Wave);

    let _ = app.update(Message::StageEvent(StageEvent::KeyClicked {
        key: PhysicalKey::Esc,
        shift: false,
        right_button: true,
    }));
    assert_eq!(
        app.draft().working().lighting.effect,
        LightingEffect::Custom
    );

    app.hardware().shutdown();
}

#[test]
fn quick_zones_select_without_mutating_then_color_selection_and_activate_custom() {
    let (_dir, mut app, observer, _clock, _hp) = setup_connected_app();
    click_and_apply(&mut app, "RGB per-key");

    // Verify all 4 Quick Zones select exact key counts without mutating Draft
    let cases = [
        ("WASD", QuickZone::Wasd, 4),
        ("Setas", QuickZone::Arrows, 4),
        ("Números", QuickZone::Numbers, 12),
        ("Modificadores", QuickZone::Modifiers, 13),
    ];
    for (label, zone, expected_len) in cases {
        click_and_apply(&mut app, label);
        assert_eq!(app.stage_selection().len(), expected_len);
        for &key in zone.keys() {
            assert!(app.stage_selection().contains(key));
        }
        assert!(!app.draft().is_dirty());
        assert_eq!(app.draft().working().lighting.effect, LightingEffect::Wave);
        assert_eq!(app.draft().working().lighting.per_key.lit_count(), 0);
    }

    // Select WASD then pick Coral Red preset swatch (#F43F5E) -> paints WASD & activates Custom
    click_and_apply(&mut app, "WASD");
    click_id_and_apply(&mut app, "swatch-4");

    assert_eq!(
        app.draft().working().lighting.effect,
        LightingEffect::Custom
    );
    assert!(app.draft().is_dirty());
    assert_eq!(app.draft().working().lighting.per_key.lit_count(), 4);
    for &key in QuickZone::Wasd.keys() {
        assert_eq!(
            app.draft().working().lighting.per_key.get(key),
            Some(PRESET_COLORS[4])
        );
    }
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
    assert_eq!(observer.recorded_reports().len(), 2 + 9);

    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("4 / 69").is_ok());
        assert!(ui.find("#F43F5E").is_ok());
    }

    // Background click clears Quick Zone selection cleanly
    let _ = app.update(Message::StageEvent(StageEvent::BackgroundClicked));
    assert!(app.stage_selection().is_empty());

    // Esc collapses picker first, then second Esc clears selection if any
    click_and_apply(&mut app, "Setas");
    assert_eq!(app.stage_selection().len(), 4);
    let _ = app.update(Message::Shortcut(Shortcut::Escape));
    assert!(!app.is_per_key_color_picker_expanded());
    assert_eq!(app.stage_selection().len(), 4);
    let _ = app.update(Message::Shortcut(Shortcut::Escape));
    assert!(app.stage_selection().is_empty());

    app.hardware().shutdown();
}

#[test]
fn multi_color_painting_erase_eyedropper_shift_select_and_simulator_stage_drags_at_bright_zero() {
    let (_dir, mut app, observer, clock, _hp) = setup_connected_app();
    click_and_apply(&mut app, "RGB per-key");

    // Pick Ice Cyan (#38BDF8) with empty selection -> updates brush without mutating Draft
    click_id_and_apply(&mut app, "swatch-1");
    assert_eq!(app.per_key_brush_color(), PRESET_COLORS[1]);
    assert!(!app.draft().is_dirty());

    // Real Simulator pointer drag directly over App::view()'s stage stack paints W -> E -> R
    {
        let mut ui = simulator_for(&app);
        let stage_bounds = ui
            .find(widget_id(STAGE_CANVAS_ID))
            .expect("stage canvas container found")
            .visible_bounds()
            .expect("stage bounds visible");
        let pts = [
            stage_key_point(stage_bounds, PhysicalKey::W),
            stage_key_point(stage_bounds, PhysicalKey::E),
            stage_key_point(stage_bounds, PhysicalKey::R),
        ];
        drag_across(&mut ui, mouse::Button::Left, &pts);
        let msgs: Vec<Message> = ui.into_messages().collect();
        for msg in msgs {
            let _ = app.update(msg);
        }
    }

    assert_eq!(
        app.draft().working().lighting.effect,
        LightingEffect::Custom
    );
    assert_eq!(app.draft().working().lighting.per_key.lit_count(), 3);
    assert!(
        app.stage_selection().is_empty(),
        "direct brush painting must not leave a sticky selection"
    );

    // Pick Coral Red (#F43F5E) for next key -> previously painted W/E/R MUST stay Ice Cyan!
    click_id_and_apply(&mut app, "swatch-4");
    for key in [PhysicalKey::W, PhysicalKey::E, PhysicalKey::R] {
        assert_eq!(
            app.draft().working().lighting.per_key.get(key),
            Some(PRESET_COLORS[1])
        );
    }

    // Paint A Coral Red
    let _ = app.update(Message::StageEvent(StageEvent::KeyClicked {
        key: PhysicalKey::A,
        shift: false,
        right_button: false,
    }));
    assert_eq!(
        app.draft().working().lighting.per_key.get(PhysicalKey::A),
        Some(PRESET_COLORS[4])
    );

    clock.advance(LIVE_PREVIEW_DEBOUNCE);
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
    assert_eq!(observer.recorded_reports().len(), 2 + 9);

    // Right-click erase E & R, then pick Amber swatch -> erased keys MUST stay unlit!
    let _ = app.update(Message::StageEvent(StageEvent::KeyClicked {
        key: PhysicalKey::E,
        shift: false,
        right_button: true,
    }));
    let _ = app.update(Message::StageEvent(StageEvent::DragKey {
        key: PhysicalKey::R,
        erase: true,
    }));
    let _ = app.update(Message::StageEvent(StageEvent::DragEnded));
    assert_eq!(
        app.draft().working().lighting.per_key.get(PhysicalKey::E),
        None
    );
    assert_eq!(
        app.draft().working().lighting.per_key.get(PhysicalKey::R),
        None
    );

    click_id_and_apply(&mut app, "swatch-5"); // Amber
    assert_eq!(app.per_key_brush_color(), PRESET_COLORS[5]);
    assert_eq!(
        app.draft().working().lighting.per_key.get(PhysicalKey::E),
        None
    );
    assert_eq!(
        app.draft().working().lighting.per_key.get(PhysicalKey::R),
        None
    );

    // Eyedropper samples W (Ice Cyan) and auto-returns to Paint without painting neighbor Q
    click_and_apply(&mut app, "Conta-gotas");
    assert_eq!(app.per_key_tool(), PerKeyTool::Eyedropper);
    {
        let mut ui = simulator_for(&app);
        let stage_bounds = ui
            .find(widget_id(STAGE_CANVAS_ID))
            .unwrap()
            .visible_bounds()
            .unwrap();
        drag_across(
            &mut ui,
            mouse::Button::Left,
            &[
                stage_key_point(stage_bounds, PhysicalKey::W),
                stage_key_point(stage_bounds, PhysicalKey::Q),
            ],
        );
        let msgs: Vec<Message> = ui.into_messages().collect();
        for msg in msgs {
            let _ = app.update(msg);
        }
    }
    assert_eq!(app.per_key_brush_color(), PRESET_COLORS[1]);
    assert_eq!(app.per_key_tool(), PerKeyTool::Paint);
    assert_eq!(
        app.draft().working().lighting.per_key.get(PhysicalKey::Q),
        None
    );

    // Shift+Click builds multi-selection without painting, then swatch colors both keys
    let _ = app.update(Message::StageEvent(StageEvent::KeyClicked {
        key: PhysicalKey::Enter,
        shift: true,
        right_button: false,
    }));
    let _ = app.update(Message::StageEvent(StageEvent::KeyClicked {
        key: PhysicalKey::Esc,
        shift: true,
        right_button: false,
    }));
    assert_eq!(app.stage_selection().len(), 2);
    assert_eq!(
        app.draft()
            .working()
            .lighting
            .per_key
            .get(PhysicalKey::Enter),
        None
    );

    click_id_and_apply(&mut app, "swatch-3"); // Violet #A855F7
    assert_eq!(
        app.draft()
            .working()
            .lighting
            .per_key
            .get(PhysicalKey::Enter),
        Some(PRESET_COLORS[3])
    );
    assert_eq!(
        app.draft().working().lighting.per_key.get(PhysicalKey::Esc),
        Some(PRESET_COLORS[3])
    );

    // Fill All paints all 69 keys; Clear All zeroes all 69 keys
    click_and_apply(&mut app, "Aplicar em Tudo");
    assert_eq!(app.draft().working().lighting.per_key.lit_count(), 69);
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("69 / 69").is_ok());
    }

    click_and_apply(&mut app, "Limpar");
    assert_eq!(app.draft().working().lighting.per_key.lit_count(), 0);

    // Brightness == 0 renders 35% dimmed preview + "LEDs desligados" chip AND canvas stays clickable
    let _ = app.update(Message::SetBrightness(0));
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("LEDs desligados").is_ok());
        let stage_bounds = ui
            .find(widget_id(STAGE_CANVAS_ID))
            .unwrap()
            .visible_bounds()
            .unwrap();
        click_at(
            &mut ui,
            mouse::Button::Left,
            stage_key_point(stage_bounds, PhysicalKey::W),
        );
        let msgs: Vec<Message> = ui.into_messages().collect();
        for msg in msgs {
            let _ = app.update(msg);
        }
    }
    let (colors, preview_bright) = per_key_preview_colors(&app.draft().working().lighting);
    assert!((preview_bright - 0.35).abs() < 1e-6);
    assert!(colors[PhysicalKey::W.index()].is_some());
    assert!(colors[PhysicalKey::Esc.index()].is_none());

    // Borracha (Erase) tool left-click erases painted key W
    click_and_apply(&mut app, "Borracha");
    assert_eq!(app.per_key_tool(), PerKeyTool::Erase);
    let _ = app.update(Message::StageEvent(StageEvent::KeyClicked {
        key: PhysicalKey::W,
        shift: false,
        right_button: false,
    }));
    assert_eq!(app.draft().working().lighting.per_key.lit_count(), 0);

    app.hardware().shutdown();
}

#[test]
fn end_to_end_per_key_apply_persists_sparse_json_and_custom_discard_reverts_0x09() {
    let (dir, mut app, observer, clock, _hp) = setup_connected_app();
    click_and_apply(&mut app, "RGB per-key");

    // Select Violet (#A855F7) and paint ISO Enter (3,14) + Esc
    click_id_and_apply(&mut app, "swatch-3");
    let _ = app.update(Message::StageEvent(StageEvent::KeyClicked {
        key: PhysicalKey::Enter,
        shift: false,
        right_button: false,
    }));
    let _ = app.update(Message::StageEvent(StageEvent::DragKey {
        key: PhysicalKey::Esc,
        erase: false,
    }));
    let _ = app.update(Message::StageEvent(StageEvent::DragEnded));

    // Debounced Live Preview fires after 90 ms
    clock.advance(LIVE_PREVIEW_DEBOUNCE);
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));

    let count_before_apply = observer.recorded_reports().len();
    click_and_apply(&mut app, "Aplicar no Teclado");
    assert!(app.is_applying());

    // Sparse JSON persisted BEFORE ApplySucceeded
    let reloaded = ProfileStore::open(dir.path()).unwrap();
    assert_eq!(
        reloaded.active_profile().lighting.effect,
        LightingEffect::Custom
    );
    assert_eq!(reloaded.active_profile().lighting.per_key.lit_count(), 2);
    assert_eq!(
        reloaded
            .active_profile()
            .lighting
            .per_key
            .get(PhysicalKey::Enter),
        Some(RgbColor::new(0xA8, 0x55, 0xF7))
    );

    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::ApplySucceeded));
    assert_eq!(app.sync_state(), SyncState::Synced);

    // Verify exact 8x 0x09 + 1x 0x07 + 20x 0x18 + 50x 0x19 sequence written on Apply
    let reports = observer.recorded_reports();
    assert_eq!(
        reports.len(),
        count_before_apply + 9 + LAYER_TOTAL_PACKETS + MACRO_TOTAL_PACKETS
    );
    let seq = &reports[count_before_apply..];
    for (n, pkt) in seq[..8].iter().enumerate() {
        assert_eq!(pkt[0], 0x01);
        assert_eq!(pkt[1], Opcode::PerKeyRgb.wire_byte());
        assert_eq!(pkt[2], 0x00);
        assert_eq!(pkt[4], n as u8);
    }
    assert_eq!(&seq[4][30..33], &[0xA8, 0x55, 0xF7]); // ISO Enter (3,14) pos 80
    assert_eq!(&seq[1][18..21], &[0xA8, 0x55, 0xF7]); // Esc (1,0) pos 22
    for &unused_pos in &UNUSED_SLOTS {
        let pkt = usize::from(unused_pos) / 18;
        let offset = 6 + (usize::from(unused_pos) % 18) * 3;
        assert_eq!(&seq[pkt][offset..offset + 3], &[0, 0, 0]);
    }
    let p07 = seq[8];
    assert_eq!(p07[1], Opcode::Lighting.wire_byte());
    assert_eq!(p07[6], 10);
    assert_eq!(p07[16], 0);
    assert_eq!(&p07[62..64], &[0x00, 0x00]);
    assert!(
        seq[9..9 + LAYER_TOTAL_PACKETS]
            .iter()
            .all(|p| p[1] == Opcode::LayerBindings.wire_byte())
    );
    assert!(
        seq[9 + LAYER_TOTAL_PACKETS..]
            .iter()
            .all(|p| p[1] == Opcode::Macro.wire_byte())
    );

    // Custom -> Custom discard reverts modified keys back to last-saved Custom map via 0x09 + 0x07
    let _ = app.update(Message::StageEvent(StageEvent::KeyClicked {
        key: PhysicalKey::W,
        shift: false,
        right_button: false,
    }));
    clock.advance(LIVE_PREVIEW_DEBOUNCE);
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
    assert_eq!(app.sync_state(), SyncState::OutOfSync);

    let before_discard = observer.recorded_reports().len();
    click_and_apply(&mut app, "Descartar");
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
    assert_eq!(app.sync_state(), SyncState::Synced);
    assert_eq!(
        app.draft().working().lighting.per_key.get(PhysicalKey::W),
        None
    );

    let after_discard = observer.recorded_reports();
    assert_eq!(after_discard.len(), before_discard + 9);
    let revert_seq = &after_discard[before_discard..];
    assert_eq!(&revert_seq[4][30..33], &[0xA8, 0x55, 0xF7]); // Enter preserved
    assert_eq!(&revert_seq[2][36..39], &[0x00, 0x00, 0x00]); // W (pos 46) reverted to off

    app.hardware().shutdown();
}
