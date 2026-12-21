use std::time::Duration;

use hhailstorm::app::{App, Message, Screen};
use hhailstorm::per_key::{PerKeyTool, QuickZone};
use hhailstorm::stage::{StageEvent, per_key_preview_colors};
use hhailstorm_core::domain::{LightingEffect, Locale, PRESET_COLORS, RgbColor, SyncState};
use hhailstorm_core::matrix::{PhysicalKey, UNUSED_SLOTS};
use hhailstorm_core::protocol::Opcode;
use hhailstorm_core::storage::ProfileStore;
use hhailstorm_hid::mock::{MockHidTransport, MockHotplug, NoopClock};
use hhailstorm_hid::transport::HardwareConnection;
use hhailstorm_hid::worker::{HardwareEvent, HardwareWorker, LIVE_PREVIEW_DEBOUNCE};
use iced::Size;
use iced_test::Simulator;
use iced_test::selector::id as widget_id;
use tempfile::TempDir;

use super::common::test_settings;

fn simulator_for(app: &App) -> Simulator<'_, Message> {
    Simulator::with_size(test_settings(), Size::new(1360.0, 820.0), app.view())
}

fn click_and_apply(app: &mut App, label: &str) {
    let mut ui = simulator_for(app);
    ui.click(label)
        .unwrap_or_else(|e| panic!("failed to click {label:?}: {e:?}"));
    let msgs: Vec<Message> = ui.into_messages().collect();
    for msg in msgs {
        let _ = app.update(msg);
    }
}

fn click_id_and_apply(app: &mut App, id_str: &'static str) {
    let mut ui = simulator_for(app);
    ui.click(widget_id(id_str))
        .unwrap_or_else(|e| panic!("failed to click id {id_str:?}: {e:?}"));
    let msgs: Vec<Message> = ui.into_messages().collect();
    for msg in msgs {
        let _ = app.update(msg);
    }
}

fn pump_until<F>(app: &mut App, mut predicate: F)
where
    F: FnMut(&HardwareEvent) -> bool,
{
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    while std::time::Instant::now() < deadline {
        if let Some(ev) = app.hardware().recv_event_timeout(Duration::from_millis(50)) {
            let matched = predicate(&ev);
            let _ = app.update(Message::HardwareEvent(ev));
            if matched {
                return;
            }
        }
    }
    panic!("timed out waiting for expected HardwareEvent");
}

fn setup_connected_app() -> (
    TempDir,
    App,
    hhailstorm_hid::mock::MockObserver,
    NoopClock,
    hhailstorm_hid::mock::MockHotplugController,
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

    app.hardware().shutdown();
}

#[test]
fn drag_paint_right_erase_eyedropper_shift_select_fill_clear_and_bright_zero_dim_preview() {
    let (_dir, mut app, observer, clock, _hp) = setup_connected_app();
    click_and_apply(&mut app, "RGB per-key");

    // Changing brush color with empty selection does NOT mutate Draft
    click_id_and_apply(&mut app, "swatch-1"); // Ice Cyan #38BDF8
    assert_eq!(app.per_key_brush_color(), PRESET_COLORS[1]);
    assert!(!app.draft().is_dirty());
    assert_eq!(app.draft().working().lighting.effect, LightingEffect::Wave);

    // Drag-paint W -> E -> R activates Custom and coalesces debounced Live Preview
    let _ = app.update(Message::StageEvent(StageEvent::KeyClicked {
        key: PhysicalKey::W,
        shift: false,
        right_button: false,
    }));
    let _ = app.update(Message::StageEvent(StageEvent::DragKey {
        key: PhysicalKey::E,
        erase: false,
    }));
    let _ = app.update(Message::StageEvent(StageEvent::DragKey {
        key: PhysicalKey::R,
        erase: false,
    }));
    let _ = app.update(Message::StageEvent(StageEvent::DragEnded));

    assert_eq!(
        app.draft().working().lighting.effect,
        LightingEffect::Custom
    );
    assert_eq!(app.draft().working().lighting.per_key.lit_count(), 3);
    for key in [PhysicalKey::W, PhysicalKey::E, PhysicalKey::R] {
        assert_eq!(
            app.draft().working().lighting.per_key.get(key),
            Some(PRESET_COLORS[1])
        );
    }

    clock.advance(LIVE_PREVIEW_DEBOUNCE);
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
    assert_eq!(observer.recorded_reports().len(), 2 + 9);

    // Right-click & right-drag always erase regardless of active Paint tool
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
    assert_eq!(app.draft().working().lighting.per_key.lit_count(), 1);
    assert_eq!(
        app.draft().working().lighting.per_key.get(PhysicalKey::E),
        None
    );
    assert_eq!(
        app.draft().working().lighting.per_key.get(PhysicalKey::R),
        None
    );

    // Change brush to Amber (#F59E0B), then use Eyedropper on W -> samples Ice Cyan & returns to Paint
    // Clear selection first via Shift-clicking the only selected key (R)
    let _ = app.update(Message::StageEvent(StageEvent::KeyClicked {
        key: PhysicalKey::R,
        shift: true,
        right_button: false,
    }));
    assert!(app.stage_selection().is_empty());
    click_id_and_apply(&mut app, "swatch-5"); // Amber
    assert_eq!(app.per_key_brush_color(), PRESET_COLORS[5]);

    click_and_apply(&mut app, "Conta-gotas");
    assert_eq!(app.per_key_tool(), PerKeyTool::Eyedropper);

    let _ = app.update(Message::StageEvent(StageEvent::KeyClicked {
        key: PhysicalKey::W,
        shift: false,
        right_button: false,
    }));
    // Accidental drag before release must not paint neighbor Q
    let _ = app.update(Message::StageEvent(StageEvent::DragKey {
        key: PhysicalKey::Q,
        erase: false,
    }));
    let _ = app.update(Message::StageEvent(StageEvent::DragEnded));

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
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("0 / 69").is_ok());
    }

    // Brightness == 0 renders 35% dimmed preview + "LEDs desligados" indicator on Screen 2
    // while keeping unlit (#000000) keys as None and lit keys as Some(color)
    let _ = app.update(Message::StageEvent(StageEvent::KeyClicked {
        key: PhysicalKey::W,
        shift: false,
        right_button: false,
    }));
    let _ = app.update(Message::SetBrightness(0));
    let (colors, preview_bright) = per_key_preview_colors(&app.draft().working().lighting);
    assert!((preview_bright - 0.35).abs() < 1e-6);
    assert!(colors[PhysicalKey::W.index()].is_some());
    assert!(colors[PhysicalKey::Esc.index()].is_none());
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("LEDs desligados").is_ok());
    }

    // Borracha (Erase) tool left-click & left-drag erases painted keys
    let _ = app.update(Message::StageEvent(StageEvent::KeyClicked {
        key: PhysicalKey::A,
        shift: false,
        right_button: false,
    }));
    click_and_apply(&mut app, "Borracha");
    assert_eq!(app.per_key_tool(), PerKeyTool::Erase);
    let _ = app.update(Message::StageEvent(StageEvent::KeyClicked {
        key: PhysicalKey::W,
        shift: false,
        right_button: false,
    }));
    let _ = app.update(Message::StageEvent(StageEvent::DragKey {
        key: PhysicalKey::A,
        erase: false,
    }));
    let _ = app.update(Message::StageEvent(StageEvent::DragEnded));
    assert_eq!(app.draft().working().lighting.per_key.lit_count(), 0);

    app.hardware().shutdown();
}

#[test]
fn end_to_end_per_key_apply_persists_sparse_json_and_writes_0x09_plus_0x07() {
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

    // Verify exact 8x 0x09 + 1x 0x07 sequence written on Apply
    let reports = observer.recorded_reports();
    assert_eq!(reports.len(), count_before_apply + 9);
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

    app.hardware().shutdown();
}
