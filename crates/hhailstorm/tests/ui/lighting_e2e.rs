use std::time::Duration;

use hhailstorm::app::{App, Message, Screen, Shortcut, StatusPillKind, status_pill};
use hhailstorm::color_picker::{ColorPickerEvent, HEX_INPUT_ID};
use hhailstorm::stage::StageEvent;
use hhailstorm_core::domain::{
    ColorMode, LightingEffect, Locale, PRESET_COLORS, RgbColor, SyncState,
};
use hhailstorm_core::protocol::{KEYMAP_TOTAL_PACKETS, Opcode};
use hhailstorm_core::storage::ProfileStore;
use hhailstorm_hid::mock::{MockHidTransport, MockHotplug, NoopClock};
use hhailstorm_hid::transport::{HardwareConnection, UdevDiagnostic};
use hhailstorm_hid::worker::{HardwareEvent, HardwareWorker};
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

#[test]
fn status_pill_enforces_strict_five_state_precedence() {
    assert_eq!(
        status_pill(&HardwareConnection::Disconnected, SyncState::Synced),
        StatusPillKind::Disconnected
    );
    assert_eq!(
        status_pill(
            &HardwareConnection::PermissionDenied(UdevDiagnostic::new("/dev/hidraw6")),
            SyncState::Synced
        ),
        StatusPillKind::PermissionDenied
    );
    let mock = MockHidTransport::connected_hailstorm("/dev/hidraw6");
    let mut session = hhailstorm_hid::session::KeyboardSession::new(mock, NoopClock::new(0));
    let info = session.probe().unwrap();
    let connected = HardwareConnection::Connected(info);

    assert_eq!(
        status_pill(&connected, SyncState::Unknown),
        StatusPillKind::Unknown
    );
    assert_eq!(
        status_pill(&connected, SyncState::OutOfSync),
        StatusPillKind::OutOfSync
    );
    assert_eq!(
        status_pill(&connected, SyncState::Synced),
        StatusPillKind::Synced
    );
}

#[test]
fn headless_e2e_launch_edit_discard_save_and_apply_lighting() {
    let dir = TempDir::new().unwrap();
    let mut store = ProfileStore::open(dir.path()).unwrap();
    store.set_locale(Some(Locale::PtBr)).unwrap();

    let mock = MockHidTransport::connected_hailstorm("/dev/hidraw6");
    let observer = mock.observer();
    let (hotplug, _hp_ctrl) = MockHotplug::new();
    let handle = HardwareWorker::spawn(mock, NoopClock::new(0x4242), hotplug);

    let mut app = App::new(store, handle);
    // Initial probe completes without writing to the keyboard
    pump_until(&mut app, |ev| {
        matches!(
            ev,
            HardwareEvent::ConnectionChanged(HardwareConnection::Connected(_))
        )
    });

    assert_eq!(app.sync_state(), SyncState::Unknown);
    assert_eq!(
        observer.recorded_reports().len(),
        2,
        "launch probe must only send 0x0D and 0x0A, never overwrite keyboard"
    );

    // Check rendered shell elements in Simulator
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Não verificado").is_ok());
        assert!(ui.find("65% ABNT2 · 69 teclas · Padrão").is_ok());
        assert!(ui.find("Onda").is_ok());
        assert!(ui.find("Arco-íris").is_ok());
        assert!(ui.find("75%").is_ok());
        assert!(ui.find("Nível 3").is_ok());
    }

    // Switch effect to Neon, pick Cor Fixa, pick Coral Red swatch (#F43F5E)
    click_and_apply(&mut app, "Neon");
    click_and_apply(&mut app, "Cor Fixa");
    click_id_and_apply(&mut app, "swatch-4");

    assert!(app.draft().is_dirty());
    assert_eq!(app.draft().working().lighting.effect, LightingEffect::Neon);
    assert_eq!(app.draft().working().lighting.color_mode, ColorMode::Fixed);
    assert_eq!(app.draft().working().lighting.color, PRESET_COLORS[4]);

    // Toggle global LED power OFF -> bright = 0 ("Desligado"), then back ON -> restores 3 (75%)
    let _ = app.update(Message::ToggleLedPower(false));
    assert_eq!(app.draft().working().lighting.brightness, 0);
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Desligado").is_ok());
    }
    let _ = app.update(Message::ToggleLedPower(true));
    assert_eq!(app.draft().working().lighting.brightness, 3);

    // Discard reverts draft cleanly
    click_and_apply(&mut app, "Descartar");
    assert!(!app.draft().is_dirty());
    assert_eq!(app.draft().working().lighting.effect, LightingEffect::Wave);

    // Re-apply edits: Neon, Cor Fixa, Violet (#A855F7), Brightness 4, Speed 1
    click_and_apply(&mut app, "Neon");
    click_and_apply(&mut app, "Cor Fixa");
    click_id_and_apply(&mut app, "swatch-3");
    let _ = app.update(Message::SetBrightness(4));
    let _ = app.update(Message::SetSpeed(1));

    // Click "Aplicar no Teclado" -> synchronously saves to disk BEFORE writing 0x07
    click_and_apply(&mut app, "Aplicar no Teclado");
    assert!(app.is_applying());

    // Inline "Aplicando…" lock visible while in flight
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Aplicando…").is_ok());
    }

    // Verify disk-save-before-write ALREADY persisted before ApplySucceeded
    let reloaded = ProfileStore::open(dir.path()).unwrap();
    assert_eq!(
        reloaded.active_profile().lighting.effect,
        LightingEffect::Neon
    );
    assert_eq!(reloaded.active_profile().lighting.color, PRESET_COLORS[3]);
    assert_eq!(reloaded.active_profile().lighting.brightness, 4);
    assert_eq!(reloaded.active_profile().lighting.speed, 1);

    // Wait for ApplySucceeded from HardwareWorker
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::ApplySucceeded));
    assert!(!app.is_applying());
    assert_eq!(app.sync_state(), SyncState::Synced);

    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Sincronizado").is_ok());
    }

    // Verify exact recorded 64-byte 0x07 + 20x 0x18 Apply packets
    let reports = observer.recorded_reports();
    let apply_slice = &reports[reports.len() - (1 + KEYMAP_TOTAL_PACKETS)..];
    let p07 = apply_slice[0];
    assert_eq!(p07[0], 0x01);
    assert_eq!(p07[1], Opcode::Lighting.wire_byte());
    assert_eq!(p07[5], 0x0E);
    assert_eq!(p07[6], 3); // Neon
    assert_eq!(p07[7], 4); // bright
    assert_eq!(p07[8], 1); // speed
    assert_eq!(&p07[9..12], &[0xA8, 0x55, 0xF7]);
    assert_eq!(p07[12], 0x00); // dir = 0
    assert_eq!(p07[14], 0x01); // on = 1
    assert_eq!(p07[16], 0x00); // colourful = 0
    assert_eq!(&p07[62..64], &[0x42, 0x42]);
    assert!(
        apply_slice[1..]
            .iter()
            .all(|p| p[1] == Opcode::LayerBindings.wire_byte())
    );

    // No-op click on already-active effect while Synced must NOT flip to OutOfSync
    click_and_apply(&mut app, "Neon");
    assert_eq!(app.sync_state(), SyncState::Synced);
    assert!(!app.draft().is_dirty());

    // Subsequent edit transitions Synced -> OutOfSync, and Discard restores Synced
    click_and_apply(&mut app, "Radar");
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
    assert_eq!(app.sync_state(), SyncState::OutOfSync);
    click_and_apply(&mut app, "Descartar");
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
    assert_eq!(app.sync_state(), SyncState::Synced);
    assert!(!app.draft().is_dirty());

    // Subsequent edit transitions Synced -> OutOfSync
    click_and_apply(&mut app, "Estático");
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
    assert_eq!(app.sync_state(), SyncState::OutOfSync);

    // Static hides Color Mode ("Arco-íris") and shows "—" for speed
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Não sincronizado").is_ok());
        assert!(ui.find("Arco-íris").is_err());
        assert!(ui.find("—").is_ok());
    }

    // Custom (Personalizado) hides Color Mode and swatches, shows "Por tecla" and "—"
    click_and_apply(&mut app, "Personalizado");
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Por tecla").is_ok());
        assert!(ui.find("Arco-íris").is_err());
        assert!(ui.find("Cor Fixa").is_err());
        assert!(ui.find("—").is_ok());
    }

    // Switch back to Static before Ctrl+S / Ctrl+Enter test
    click_and_apply(&mut app, "Estático");
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
    let reports_before_save = observer.recorded_reports().len();

    // Ctrl+S saves Draft to disk without sending any USB write
    let _ = app.update(Message::Shortcut(Shortcut::Save));
    assert!(!app.draft().is_dirty());
    assert_eq!(observer.recorded_reports().len(), reports_before_save);
    let reloaded2 = ProfileStore::open(dir.path()).unwrap();
    assert_eq!(
        reloaded2.active_profile().lighting.effect,
        LightingEffect::Static
    );

    // Ctrl+Enter applies Static (0x07) + 20x 0x18 to the keyboard
    let _ = app.update(Message::Shortcut(Shortcut::Apply));
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::ApplySucceeded));
    assert_eq!(app.sync_state(), SyncState::Synced);
    let reports2 = observer.recorded_reports();
    assert_eq!(
        reports2.len(),
        reports_before_save + 1 + KEYMAP_TOTAL_PACKETS
    );
    let p07_second = reports2[reports_before_save];
    assert_eq!(p07_second[1], Opcode::Lighting.wire_byte());
    assert_eq!(p07_second[6], 0); // Static
    assert_eq!(p07_second[16], 0); // colourful = 0

    app.hardware().shutdown();
}

#[test]
fn apply_write_error_keeps_saved_profile_closes_handle_and_shows_banner() {
    let dir = TempDir::new().unwrap();
    let mut store = ProfileStore::open(dir.path()).unwrap();
    store.set_locale(Some(Locale::EnUs)).unwrap();

    let mock = MockHidTransport::connected_hailstorm("/dev/hidraw6");
    let observer = mock.observer();
    let (hotplug, _hp_ctrl) = MockHotplug::new();
    let handle = HardwareWorker::spawn(mock, NoopClock::new(0x0101), hotplug);

    let mut app = App::new(store, handle);
    pump_until(&mut app, |ev| {
        matches!(
            ev,
            HardwareEvent::ConnectionChanged(HardwareConnection::Connected(_))
        )
    });

    click_and_apply(&mut app, "Radar");
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));

    observer.fail_next_write("EIO: cable unplugged");
    click_and_apply(&mut app, "Apply to Keyboard");
    pump_until(&mut app, |ev| {
        matches!(ev, HardwareEvent::ApplyFailed { .. })
    });

    assert!(!app.is_applying());
    assert_eq!(app.sync_state(), SyncState::Disconnected);
    assert!(!observer.is_open());
    assert!(app.error_banner().is_some());

    // Profile is still safely persisted on disk despite hardware error
    let reloaded = ProfileStore::open(dir.path()).unwrap();
    assert_eq!(
        reloaded.active_profile().lighting.effect,
        LightingEffect::Radar
    );

    app.hardware().shutdown();
}

#[test]
fn iluminacao_inline_color_picker_updates_draft_telemetry_esc_collapse_and_custom_jump() {
    let dir = TempDir::new().unwrap();
    let mut store = ProfileStore::open(dir.path()).unwrap();
    store.set_locale(Some(Locale::PtBr)).unwrap();

    let mock = MockHidTransport::connected_hailstorm("/dev/hidraw6");
    let (hotplug, _hp_ctrl) = MockHotplug::new();
    let handle = HardwareWorker::spawn(mock, NoopClock::new(0x0202), hotplug);

    let mut app = App::new(store, handle);
    pump_until(&mut app, |ev| {
        matches!(
            ev,
            HardwareEvent::ConnectionChanged(HardwareConnection::Connected(_))
        )
    });

    // Default Wave + Arco-íris hides the base color picker
    assert!(!app.is_color_picker_expanded());
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Alterar").is_err());
    }

    // Switch to Static -> color picker appears collapsed by default
    click_and_apply(&mut app, "Estático");
    assert!(!app.is_color_picker_expanded());
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Alterar").is_ok());
        assert!(ui.find("Ocultar").is_err());
        assert!(ui.find("HEX").is_err());
    }

    // Click "Alterar" to expand inline HSV/Hex panel
    click_and_apply(&mut app, "Alterar");
    assert!(app.is_color_picker_expanded());
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Ocultar").is_ok());
        assert!(ui.find("HEX").is_ok());
        assert!(ui.find(widget_id(HEX_INPUT_ID)).is_ok());
    }

    // Valid hex edit updates Draft lighting color and Cor telemetry card
    let _ = app.update(Message::ColorPicker(ColorPickerEvent::HexChanged(
        "#12abef".to_string(),
    )));
    assert_eq!(
        app.draft().working().lighting.color,
        RgbColor::new(0x12, 0xAB, 0xEF)
    );
    assert!(app.draft().is_dirty());
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("#12ABEF").is_ok());
    }

    // Invalid hex edit must NOT overwrite Draft color
    let _ = app.update(Message::ColorPicker(ColorPickerEvent::HexChanged(
        "#ZZZZZZ".to_string(),
    )));
    assert_eq!(
        app.draft().working().lighting.color,
        RgbColor::new(0x12, 0xAB, 0xEF)
    );

    // Esc collapses the color picker
    let _ = app.update(Message::Shortcut(Shortcut::Escape));
    assert!(!app.is_color_picker_expanded());
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Alterar").is_ok());
        assert!(ui.find("HEX").is_err());
    }

    // Selecting Custom ("Personalizado") hides color picker and shows "Editar teclas →"
    click_and_apply(&mut app, "Personalizado");
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Alterar").is_err());
        assert!(ui.find("Editar teclas →").is_ok());
    }

    // Clicking "Editar teclas →" navigates to Screen::PerKeyRgb
    click_and_apply(&mut app, "Editar teclas →");
    assert_eq!(app.screen(), Screen::PerKeyRgb);

    // Return to Lighting, confirm clicking stage in Custom also navigates to PerKeyRgb
    click_and_apply(&mut app, "Iluminação");
    assert_eq!(app.screen(), Screen::Lighting);
    let _ = app.update(Message::StageEvent(StageEvent::StageClicked));
    assert_eq!(app.screen(), Screen::PerKeyRgb);

    app.hardware().shutdown();
}
