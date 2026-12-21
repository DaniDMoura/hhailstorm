use std::time::Duration;

use hhailstorm::app::{App, Message, Shortcut, StatusPillKind, status_pill};
use hhailstorm::assets::{FONT_INTER_BYTES, FONT_MONO_BYTES};
use hhailstorm::theme::FONT_UI;
use hhailstorm_core::domain::{ColorMode, LightingEffect, Locale, PRESET_COLORS, SyncState};
use hhailstorm_core::protocol::Opcode;
use hhailstorm_core::storage::ProfileStore;
use hhailstorm_hid::mock::{MockHidTransport, MockHotplug, NoopClock};
use hhailstorm_hid::transport::{HardwareConnection, UdevDiagnostic};
use hhailstorm_hid::worker::{HardwareEvent, HardwareWorker};
use iced::{Settings, Size};
use iced_test::Simulator;
use iced_test::selector::id as widget_id;
use tempfile::TempDir;

fn test_settings() -> Settings {
    Settings {
        default_font: FONT_UI,
        fonts: vec![FONT_INTER_BYTES.into(), FONT_MONO_BYTES.into()],
        ..Settings::default()
    }
}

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

    // Verify exact recorded 64-byte 0x07 Apply packet
    let reports = observer.recorded_reports();
    let p07 = *reports.last().expect("apply packet recorded");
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

    // Ctrl+Enter applies Static (0x07) to the keyboard
    let _ = app.update(Message::Shortcut(Shortcut::Apply));
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::ApplySucceeded));
    assert_eq!(app.sync_state(), SyncState::Synced);
    let reports2 = observer.recorded_reports();
    assert_eq!(reports2.len(), reports_before_save + 1);
    let last = reports2.last().unwrap();
    assert_eq!(last[6], 0); // Static
    assert_eq!(last[16], 0); // colourful = 0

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
