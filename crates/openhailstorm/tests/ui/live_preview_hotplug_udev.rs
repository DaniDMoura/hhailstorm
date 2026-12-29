use std::time::Duration;

use super::common::{click_and_apply, pump_until, simulator_for};
use openhailstorm::app::{App, Message};
use openhailstorm_core::domain::{LightingEffect, Locale, SyncState};
use openhailstorm_core::protocol::Opcode;
use openhailstorm_core::storage::ProfileStore;
use openhailstorm_hid::mock::{MockHidTransport, MockHotplug, NoopClock};
use openhailstorm_hid::transport::{HardwareConnection, UDEV_RULE, udev_setup_command};
use openhailstorm_hid::worker::{HardwareEvent, HardwareWorker, LIVE_PREVIEW_DEBOUNCE};
use tempfile::TempDir;

#[test]
fn live_preview_discrete_debounce_discard_revert_and_sync_transitions() {
    let dir = TempDir::new().unwrap();
    let mut store = ProfileStore::open(dir.path()).unwrap();
    assert!(
        store.state().live_preview_enabled,
        "live_preview_enabled must default to true in state.json"
    );
    store.set_locale(Some(Locale::PtBr)).unwrap();

    let mock = MockHidTransport::connected_hailstorm("/dev/hidraw6");
    let observer = mock.observer();
    let clock = NoopClock::new(0x1234);
    let (hotplug, _hp_ctrl) = MockHotplug::new();
    let handle = HardwareWorker::spawn(mock, clock.clone(), hotplug);

    let mut app = App::new(store, handle);
    pump_until(&mut app, |ev| {
        matches!(
            ev,
            HardwareEvent::ConnectionChanged(HardwareConnection::Connected(_))
        )
    });
    assert_eq!(app.sync_state(), SyncState::Unknown);
    assert_eq!(observer.recorded_reports().len(), 2); // 0x0D, 0x0A

    // Discrete click sends immediate standalone 0x07 preview while preserving Unknown
    click_and_apply(&mut app, "Neon");
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
    assert_eq!(app.sync_state(), SyncState::Unknown);
    let reports = observer.recorded_reports();
    assert_eq!(reports.len(), 3);
    assert_eq!(reports[2][1], Opcode::Lighting.wire_byte());
    assert_eq!(reports[2][6], LightingEffect::Neon.wire_id());

    // Drag brightness slider rapidly -> debounced (~90 ms) into a single 0x07
    let _ = app.update(Message::SetBrightness(1));
    let _ = app.update(Message::SetBrightness(2));
    let _ = app.update(Message::SetBrightness(4));
    clock.advance(LIVE_PREVIEW_DEBOUNCE - Duration::from_millis(1));
    assert_eq!(
        app.hardware().recv_event_timeout(Duration::from_millis(30)),
        None
    );
    clock.advance(Duration::from_millis(1));
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
    let reports = observer.recorded_reports();
    assert_eq!(reports.len(), 4);
    assert_eq!(reports[3][6], LightingEffect::Neon.wire_id());
    assert_eq!(reports[3][7], 4);

    // Discard reverts hardware LEDs to active Profile's last-saved Lighting (Wave, bright 3)
    click_and_apply(&mut app, "Descartar");
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
    assert!(!app.draft().is_dirty());
    assert_eq!(app.sync_state(), SyncState::Unknown);
    let reports = observer.recorded_reports();
    assert_eq!(reports.len(), 5);
    assert_eq!(reports[4][6], LightingEffect::Wave.wire_id());
    assert_eq!(reports[4][7], 3);

    // Full Apply transitions to Synced
    click_and_apply(&mut app, "Aplicar no Teclado");
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::ApplySucceeded));
    assert_eq!(app.sync_state(), SyncState::Synced);

    // Editing while Synced sends Live Preview and transitions Synced -> OutOfSync
    click_and_apply(&mut app, "Radar");
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
    assert_eq!(app.sync_state(), SyncState::OutOfSync);
    assert_eq!(
        observer.recorded_reports().last().unwrap()[6],
        LightingEffect::Radar.wire_id()
    );

    // Discarding reverts LEDs to Wave and restores Synced
    click_and_apply(&mut app, "Descartar");
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
    assert_eq!(app.sync_state(), SyncState::Synced);
    assert_eq!(
        observer.recorded_reports().last().unwrap()[6],
        LightingEffect::Wave.wire_id()
    );

    app.hardware().shutdown();
}

#[test]
fn live_preview_disabled_in_state_json_sends_no_preview_packets() {
    let dir = TempDir::new().unwrap();
    let mut store = ProfileStore::open(dir.path()).unwrap();
    store.set_locale(Some(Locale::PtBr)).unwrap();
    store.set_live_preview_enabled(false).unwrap();

    let mock = MockHidTransport::connected_hailstorm("/dev/hidraw6");
    let observer = mock.observer();
    let clock = NoopClock::new(0x1111);
    let (hotplug, _hp_ctrl) = MockHotplug::new();
    let handle = HardwareWorker::spawn(mock, clock.clone(), hotplug);

    let mut app = App::new(store, handle);
    pump_until(&mut app, |ev| {
        matches!(
            ev,
            HardwareEvent::ConnectionChanged(HardwareConnection::Connected(_))
        )
    });

    click_and_apply(&mut app, "Neon");
    let _ = app.update(Message::SetBrightness(4));
    clock.advance(Duration::from_millis(200));
    click_and_apply(&mut app, "Descartar");

    assert_eq!(
        app.hardware().recv_event_timeout(Duration::from_millis(40)),
        None
    );
    assert_eq!(
        observer.recorded_reports().len(),
        2,
        "only initial 0x0D/0x0A probe packets should be sent when live preview is disabled"
    );

    app.hardware().shutdown();
}

#[test]
fn hotplug_disconnect_preserves_draft_offline_editing_and_reconnect_enters_unknown() {
    let dir = TempDir::new().unwrap();
    let mut store = ProfileStore::open(dir.path()).unwrap();
    store.set_locale(Some(Locale::PtBr)).unwrap();

    let mock = MockHidTransport::connected_hailstorm("/dev/hidraw6");
    let observer = mock.observer();
    let clock = NoopClock::new(0x2222);
    let (hotplug, hp_ctrl) = MockHotplug::new();
    let handle = HardwareWorker::spawn(mock, clock.clone(), hotplug);

    let mut app = App::new(store, handle);
    pump_until(&mut app, |ev| {
        matches!(
            ev,
            HardwareEvent::ConnectionChanged(HardwareConnection::Connected(_))
        )
    });

    // Apply once so we start in Synced
    click_and_apply(&mut app, "Aplicar no Teclado");
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::ApplySucceeded));
    assert_eq!(app.sync_state(), SyncState::Synced);

    // Edit lighting and queue a debounced drag
    click_and_apply(&mut app, "Neon");
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
    let _ = app.update(Message::SetBrightness(1));
    let packets_before_unplug = observer.recorded_reports().len();

    // Unplug keyboard via hotplug -> handle closed, pending preview cancelled, Draft intact
    observer.set_disconnected();
    hp_ctrl.emit_removed(Some("/dev/hidraw6".to_string()));
    pump_until(&mut app, |ev| {
        matches!(
            ev,
            HardwareEvent::ConnectionChanged(HardwareConnection::Disconnected)
        )
    });
    assert!(!observer.is_open());
    assert_eq!(app.sync_state(), SyncState::Disconnected);
    assert!(app.draft().is_dirty());
    assert_eq!(app.draft().working().lighting.effect, LightingEffect::Neon);
    assert_eq!(app.draft().working().lighting.brightness, 1);

    // Advancing clock must NOT send the cancelled debounced preview
    clock.advance(Duration::from_millis(200));
    assert_eq!(observer.recorded_reports().len(), packets_before_unplug);

    // Offline editing & Salvar/Descartar remain fully functional while Disconnected
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Desconectado").is_ok());
    }
    click_and_apply(&mut app, "Salvar");
    assert!(!app.draft().is_dirty());
    let saved_offline = ProfileStore::open(dir.path()).unwrap();
    assert_eq!(
        saved_offline.active_profile().lighting.effect,
        LightingEffect::Neon
    );

    // Make another unsaved edit offline, then replug keyboard
    click_and_apply(&mut app, "Radar");
    assert!(app.draft().is_dirty());
    let packets_before_replug = observer.recorded_reports().len();

    observer.set_firmware_csv("WM32W5152,01,KB,EZ,MK69_JLRGB,1.05");
    observer.set_connected("/dev/hidraw7");
    hp_ctrl.emit_added(Some("/dev/hidraw7".to_string()));
    pump_until(&mut app, |ev| {
        matches!(
            ev,
            HardwareEvent::ConnectionChanged(HardwareConnection::Connected(_))
        )
    });

    // Reconnect updates firmware info, preserves unsaved Draft, enters Unknown, never auto-applies
    assert_eq!(app.sync_state(), SyncState::Unknown);
    assert!(app.draft().is_dirty());
    assert_eq!(app.draft().working().lighting.effect, LightingEffect::Radar);
    assert!(matches!(
        app.connection(),
        HardwareConnection::Connected(info)
            if info.path == "/dev/hidraw7" && info.firmware.version.as_deref() == Some("1.05")
    ));
    let new_packets = &observer.recorded_reports()[packets_before_replug..];
    assert_eq!(new_packets.len(), 2); // 0x0D and 0x0A only
    assert_eq!(new_packets[0][1], Opcode::FirmwareQuery.wire_byte());
    assert_eq!(new_packets[1][1], Opcode::EffectsQuery.wire_byte());

    // Offline-style Descartar still works after reconnect
    click_and_apply(&mut app, "Descartar");
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
    assert!(!app.draft().is_dirty());
    assert_eq!(app.draft().working().lighting.effect, LightingEffect::Neon);

    app.hardware().shutdown();
}

#[test]
fn eacces_shows_distinct_pill_and_banner_and_recovers_via_recheck() {
    let dir = TempDir::new().unwrap();
    let mut store = ProfileStore::open(dir.path()).unwrap();
    store.set_locale(Some(Locale::PtBr)).unwrap();

    let mock = MockHidTransport::permission_denied("/dev/hidraw6");
    let observer = mock.observer();
    let (hotplug, _hp_ctrl) = MockHotplug::new();
    let handle = HardwareWorker::spawn(mock, NoopClock::new(0x0000), hotplug);

    let mut app = App::new(store, handle);
    pump_until(&mut app, |ev| {
        matches!(
            ev,
            HardwareEvent::ConnectionChanged(HardwareConnection::PermissionDenied(_))
        )
    });

    // Distinct status pill + actionable non-blocking banner with rule, Copiar comando & Verificar novamente
    let expected_cmd = udev_setup_command();
    assert!(expected_cmd.contains(UDEV_RULE));
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Sem permissão HID").is_ok());
        assert!(ui.find("Desconectado").is_err());
        assert!(ui.find("Copiar comando").is_ok());
        assert!(ui.find("Verificar novamente").is_ok());
        assert!(ui.find(expected_cmd.as_str()).is_ok());
    }

    // Offline Draft editing & Salvar remain unlocked during EACCES
    click_and_apply(&mut app, "Estático");
    assert!(app.draft().is_dirty());
    click_and_apply(&mut app, "Salvar");
    assert!(!app.draft().is_dirty());

    // User clicks Copiar comando -> banner stays non-blocking and acknowledges copy
    click_and_apply(&mut app, "Copiar comando");
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Comando copiado").is_ok());
    }

    // User fixes udev permissions and clicks Verificar novamente -> recovers to Connected / Unknown
    observer.set_connected("/dev/hidraw6");
    click_and_apply(&mut app, "Verificar novamente");
    pump_until(&mut app, |ev| {
        matches!(
            ev,
            HardwareEvent::ConnectionChanged(HardwareConnection::Connected(_))
        )
    });

    assert_eq!(app.sync_state(), SyncState::Unknown);
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Não verificado").is_ok());
        assert!(ui.find("Verificar novamente").is_err());
    }

    app.hardware().shutdown();
}

#[test]
fn apply_failure_shows_retry_banner_and_recovers_with_guaranteed_handle_closure() {
    let dir = TempDir::new().unwrap();
    let mut store = ProfileStore::open(dir.path()).unwrap();
    store.set_locale(Some(Locale::PtBr)).unwrap();

    let mock = MockHidTransport::connected_hailstorm("/dev/hidraw6");
    let observer = mock.observer();
    let (hotplug, _hp_ctrl) = MockHotplug::new();
    let handle = HardwareWorker::spawn(mock, NoopClock::new(0x5566), hotplug);

    let mut app = App::new(store, handle);
    pump_until(&mut app, |ev| {
        matches!(
            ev,
            HardwareEvent::ConnectionChanged(HardwareConnection::Connected(_))
        )
    });

    click_and_apply(&mut app, "Radar");
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));

    // Inject mid-Apply I/O error
    observer.fail_next_write("EIO: cable bumped during Apply");
    click_and_apply(&mut app, "Aplicar no Teclado");
    pump_until(&mut app, |ev| {
        matches!(ev, HardwareEvent::ApplyFailed { .. })
    });

    // Handle is closed, saved Profile stays on disk, and banner offers "Tentar novamente"
    assert!(!observer.is_open());
    assert!(!app.is_applying());
    assert_eq!(app.sync_state(), SyncState::Disconnected);
    let persisted = ProfileStore::open(dir.path()).unwrap();
    assert_eq!(
        persisted.active_profile().lighting.effect,
        LightingEffect::Radar
    );

    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Tentar novamente").is_ok());
        assert!(ui.find("Desconectado").is_ok());
    }

    // If retry encounters EACCES, only the udev banner shows (no duplicate Apply-failure banner)
    observer.set_permission_denied("/dev/hidraw6");
    click_and_apply(&mut app, "Tentar novamente");
    pump_until(&mut app, |ev| {
        matches!(
            ev,
            HardwareEvent::ApplyFailed {
                connection: HardwareConnection::PermissionDenied(_),
                ..
            }
        )
    });
    assert!(app.error_banner().is_none());
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Sem permissão HID").is_ok());
        assert!(ui.find("Verificar novamente").is_ok());
        assert!(ui.find("Tentar novamente").is_err());
    }

    // Restore permissions and re-check, then retry/apply succeeds cleanly
    observer.set_connected("/dev/hidraw6");
    click_and_apply(&mut app, "Verificar novamente");
    pump_until(&mut app, |ev| {
        matches!(
            ev,
            HardwareEvent::ConnectionChanged(HardwareConnection::Connected(_))
        )
    });
    observer.fail_next_write("EIO: transient second bump");
    click_and_apply(&mut app, "Aplicar no Teclado");
    pump_until(&mut app, |ev| {
        matches!(ev, HardwareEvent::ApplyFailed { .. })
    });
    assert!(!observer.is_open());

    // Clicking "Tentar novamente" re-opens handle, completes Apply, clears banner, and enters Synced
    click_and_apply(&mut app, "Tentar novamente");
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::ApplySucceeded));

    assert!(observer.is_open());
    assert!(!app.is_applying());
    assert_eq!(app.sync_state(), SyncState::Synced);
    assert!(app.error_banner().is_none());

    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Sincronizado").is_ok());
        assert!(ui.find("Tentar novamente").is_err());
    }

    app.hardware().shutdown();
}
