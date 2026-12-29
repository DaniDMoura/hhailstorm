use std::fs;
use std::time::{Duration, Instant};

use iced::{Event, Point, mouse, window};
use iced_test::selector::id as widget_id;
use openhailstorm::app::{App, Message, Screen, Shortcut};
use openhailstorm::assets::{APP_REPOSITORY, APP_VERSION};
use openhailstorm::key_bindings::KeyBindingsEvent;
use openhailstorm::macros::MacrosEvent;
use openhailstorm::settings::{
    SETTINGS_COPY_PATH_ID, SETTINGS_COPY_UDEV_ID, SETTINGS_LIVE_PREVIEW_ID, SETTINGS_RECHECK_ID,
};
use openhailstorm::stage::StageEvent;
use openhailstorm_core::domain::{ColorMode, KeyBinding, Layer, LightingEffect, Locale, SyncState};
use openhailstorm_core::matrix::PhysicalKey;
use openhailstorm_core::protocol::Opcode;
use openhailstorm_core::storage::ProfileStore;
use openhailstorm_hid::mock::{MockHidTransport, MockHotplug, NoopClock};
use openhailstorm_hid::transport::{HardwareConnection, UDEV_RULE_FILENAME, udev_setup_command};
use openhailstorm_hid::worker::{HardwareEvent, HardwareWorker};
use tempfile::TempDir;

use super::common::{
    DEFAULT_SIZE, click_and_apply, click_at, click_id_and_apply, pump_until, scroll_inspector,
    setup_connected_app_with_store, simulator_for,
};

#[test]
fn settings_screen_omits_unverified_controls_and_draft_footer_with_passive_stage_and_about() {
    let dir = TempDir::new().unwrap();
    let mut store = ProfileStore::open(dir.path()).unwrap();
    store.set_locale(Some(Locale::PtBr)).unwrap();

    let mock = MockHidTransport::connected_hailstorm("/dev/hidraw6");
    let (hotplug, _hp_ctrl) = MockHotplug::new();
    let handle = HardwareWorker::spawn(mock, NoopClock::new(0x0102), hotplug);

    let mut app = App::new(store, handle);
    pump_until(&mut app, |ev| {
        matches!(
            ev,
            HardwareEvent::ConnectionChanged(HardwareConnection::Connected(_))
        )
    });

    // Switch lighting to Custom first so we can verify Settings stage remains passive
    click_and_apply(&mut app, "Personalizado");
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));

    // Navigate to Screen 5 (Configurações)
    click_and_apply(&mut app, "Configurações");
    assert_eq!(app.screen(), Screen::Settings);
    assert_eq!(app.title(), "Open Hailstorm");

    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Open Hailstorm").is_ok());

        // Strictly omit all 6 unverified Stitch hardware controls
        for forbidden in [
            "Taxa de Polling",
            "Tempo de Debounce",
            "Anti-Ghosting",
            "Bloquear Tecla Win",
            "Suspensão de LEDs",
            "Atualizar FW",
        ] {
            assert!(
                ui.find(forbidden).is_err(),
                "unverified control {forbidden:?} must be omitted from Settings"
            );
        }

        // Strictly omit pinned 3-action Draft footer on Screen 5
        for footer_action in ["Descartar", "Salvar", "Aplicar no Teclado"] {
            assert!(
                ui.find(footer_action).is_err(),
                "Draft footer button {footer_action:?} must be omitted on Settings"
            );
        }

        // 4 Screen-5 telemetry cards
        assert!(ui.find("Firmware").is_ok());
        assert!(ui.find("1.04").is_ok());
        assert!(ui.find("Dispositivo").is_ok());
        assert!(ui.find("4A4C:E987 · hidraw6").is_ok());
        assert!(ui.find("Renderizador").is_ok());
        assert!(ui.find("tiny-skia").is_ok());
        assert!(ui.find("tiny-skia (CPU fallback)").is_ok());
        assert!(ui.find("Prévia ao Vivo").is_ok());
        assert!(ui.find("Ativada").is_ok());

        // About card: version, repository link, MIT + OFL-1.1 + THIRD_PARTY_LICENSES.md
        assert!(ui.find(format!("v{APP_VERSION}").as_str()).is_ok());
        assert!(ui.find(APP_REPOSITORY).is_ok());
        assert!(ui.find("MIT").is_ok());
        assert!(ui.find("Inter · Spline Sans Mono (OFL-1.1)").is_ok());
        assert!(ui.find("THIRD_PARTY_LICENSES.md").is_ok());
    }

    // Active renderer updates cleanly to wgpu (GPU) and back to tiny-skia via live StageCanvas draw + RedrawRequested
    let _ = app.update(Message::StageEvent(StageEvent::RendererDetected {
        is_tiny_skia: false,
    }));
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("wgpu").is_ok());
        assert!(ui.find("wgpu (GPU)").is_ok());

        // Trigger a frame draw under tiny-skia followed by RedrawRequested -> StageCanvas reports CPU fallback
        let _ = ui.snapshot(&app.theme());
        ui.simulate([Event::Window(
            window::Event::RedrawRequested(Instant::now()),
        )]);
        let msgs: Vec<Message> = ui.into_messages().collect();
        for msg in msgs {
            let _ = app.update(msg);
        }
    }
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("tiny-skia").is_ok());
        assert!(ui.find("tiny-skia (CPU fallback)").is_ok());
    }

    // Stage on Screen 5 is passive even when LightingEffect::Custom is active
    let mut ui = simulator_for(&app);
    click_at(&mut ui, mouse::Button::Left, Point::new(560.0, 410.0));
    for msg in ui.into_messages() {
        let _ = app.update(msg);
    }
    assert_eq!(
        app.screen(),
        Screen::Settings,
        "clicking passive Settings stage must not navigate to Per-Key RGB"
    );

    app.hardware().shutdown();
}

#[test]
fn diagnostics_reflect_connected_disconnected_and_permission_denied_states() {
    let dir = TempDir::new().unwrap();
    let mut store = ProfileStore::open(dir.path()).unwrap();
    store.set_locale(Some(Locale::PtBr)).unwrap();

    // Start Disconnected
    let mock = MockHidTransport::disconnected();
    let observer = mock.observer();
    let (hotplug, _hp_ctrl) = MockHotplug::new();
    let handle = HardwareWorker::spawn(mock, NoopClock::new(0x0001), hotplug);

    let mut app = App::new(store, handle);
    pump_until(&mut app, |ev| {
        matches!(
            ev,
            HardwareEvent::ConnectionChanged(HardwareConnection::Disconnected)
        )
    });

    click_and_apply(&mut app, "Configurações");
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Desconectado").is_ok());
        assert!(ui.find("4A4C:E987").is_ok());
        assert!(ui.find("—").is_ok());
        assert!(ui.find("WM32W5152,01,KB,EZ,MK69_JLRGB,1.04").is_err());
        assert!(ui.find(widget_id(SETTINGS_RECHECK_ID)).is_ok());
    }

    // Factory Reset must be disabled while Disconnected
    let _ = app.update(Message::RequestFactoryReset);
    assert!(!app.is_factory_reset_modal_open());

    // Transition to PermissionDenied (EACCES) via Re-check
    observer.set_permission_denied("/dev/hidraw6");
    click_id_and_apply(&mut app, SETTINGS_RECHECK_ID);
    pump_until(&mut app, |ev| {
        matches!(
            ev,
            HardwareEvent::ConnectionChanged(HardwareConnection::PermissionDenied(_))
        )
    });

    let expected_cmd = udev_setup_command();
    assert!(expected_cmd.contains(UDEV_RULE_FILENAME));
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Sem permissão HID (EACCES)").is_ok());
        assert!(ui.find("/dev/hidraw6").is_ok());
        assert!(ui.find("4A4C:E987 · hidraw6").is_ok());
        assert!(ui.find(expected_cmd.as_str()).is_ok());
        assert!(ui.find(widget_id(SETTINGS_COPY_UDEV_ID)).is_ok());
        assert!(ui.find(widget_id(SETTINGS_RECHECK_ID)).is_ok());
    }

    // Factory Reset must remain disabled under EACCES
    let _ = app.update(Message::RequestFactoryReset);
    assert!(!app.is_factory_reset_modal_open());

    // Copy udev command acknowledges copy without blocking
    click_id_and_apply(&mut app, SETTINGS_COPY_UDEV_ID);
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Comando copiado").is_ok());
    }

    // Clicking the EACCES status pill from Screen 1 jumps directly to Screen 5 (Configurações)
    click_and_apply(&mut app, "Iluminação");
    assert_eq!(app.screen(), Screen::Lighting);
    click_and_apply(&mut app, "Sem permissão HID");
    assert_eq!(app.screen(), Screen::Settings);

    // Fix udev permissions & click Verificar novamente -> Connected diagnostics + green OK
    observer.set_connected("/dev/hidraw6");
    click_id_and_apply(&mut app, SETTINGS_RECHECK_ID);
    pump_until(&mut app, |ev| {
        matches!(
            ev,
            HardwareEvent::ConnectionChanged(HardwareConnection::Connected(_))
        )
    });

    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("WM32W5152,01,KB,EZ,MK69_JLRGB,1.04").is_ok());
        assert!(ui.find("/dev/hidraw6").is_ok());
        assert!(ui.find("4A4C:E987 · hidraw6").is_ok());
        assert!(ui.find("OK").is_ok());
        assert!(ui.find("Não verificado").is_ok());
        assert!(ui.find("Mostrar regra udev").is_ok());
    }

    // Expandable udev rule card works for manual troubleshooting even when Connected
    click_and_apply(&mut app, "Mostrar regra udev");
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find(expected_cmd.as_str()).is_ok());
        assert!(ui.find("Ocultar regra udev").is_ok());
    }
    click_and_apply(&mut app, "Ocultar regra udev");

    // Apply once on Screen 1 so informational last_applied appears in Settings diagnostics
    click_and_apply(&mut app, "Iluminação");
    click_and_apply(&mut app, "Aplicar no Teclado");
    assert!(app.is_applying());
    // Mid-Apply must block Factory Reset modal from opening
    let _ = app.update(Message::RequestFactoryReset);
    assert!(!app.is_factory_reset_modal_open());
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::ApplySucceeded));

    click_and_apply(&mut app, "Configurações");
    let reloaded = ProfileStore::open(dir.path()).unwrap();
    let applied = reloaded
        .state()
        .last_applied
        .as_ref()
        .expect("last_applied recorded");
    let expected_last_applied = format!("Padrão · {}", applied.applied_at);
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Sincronizado").is_ok());
        assert!(ui.find(expected_last_applied.as_str()).is_ok());
    }

    app.hardware().shutdown();
}

#[test]
fn live_language_toggle_switches_all_screens_persists_state_json_and_preserves_dirty_draft() {
    let dir = TempDir::new().unwrap();
    let mut store = ProfileStore::open(dir.path()).unwrap();
    store.set_locale(Some(Locale::PtBr)).unwrap();

    let mock = MockHidTransport::connected_hailstorm("/dev/hidraw6");
    let (hotplug, _hp_ctrl) = MockHotplug::new();
    let handle = HardwareWorker::spawn(mock, NoopClock::new(0x0010), hotplug);

    let mut app = App::new(store, handle);
    pump_until(&mut app, |ev| {
        matches!(
            ev,
            HardwareEvent::ConnectionChanged(HardwareConnection::Connected(_))
        )
    });

    // Make unsaved Draft edits on Screen 1
    click_and_apply(&mut app, "Neon");
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
    click_and_apply(&mut app, "Cor Fixa");
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
    let _ = app.update(Message::SetBrightness(4));
    assert!(app.draft().is_dirty());

    // Switch to Settings and toggle language live to English (US)
    click_and_apply(&mut app, "Configurações");
    click_and_apply(&mut app, "English (US)");

    // Dirty Draft is preserved intact
    assert!(app.draft().is_dirty());
    assert_eq!(app.draft().working().lighting.effect, LightingEffect::Neon);
    assert_eq!(app.draft().working().lighting.color_mode, ColorMode::Fixed);
    assert_eq!(app.draft().working().lighting.brightness, 4);

    // Persisted immediately to state.json
    let reloaded = ProfileStore::open(dir.path()).unwrap();
    assert_eq!(reloaded.state().locale, Some(Locale::EnUs));

    // All UI labels switched live across sidebar, header, status pill, and Settings
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Lighting").is_ok());
        assert!(ui.find("Per-Key RGB").is_ok());
        assert!(ui.find("Key Bindings").is_ok());
        assert!(ui.find("Macros").is_ok());
        assert!(ui.find("Settings").is_ok());
        assert!(ui.find("Profiles").is_ok());
        assert!(ui.find("Unverified").is_ok());
        assert!(ui.find("65% ABNT2 · 69 keys").is_ok());
        assert!(ui.find("Padrão").is_ok());
        assert!(ui.find("●").is_ok());
        assert!(ui.find("Hardware & Diagnostics").is_ok());
        assert!(ui.find("App Preferences").is_ok());
        assert!(ui.find("Maintenance & About").is_ok());
        assert!(ui.find("Factory Reset").is_ok());
    }

    // Navigate across Screens 1-4 -> English labels active on all 5 screens AND dirty Draft intact
    click_and_apply(&mut app, "Lighting");
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Global Lighting").is_ok());
        assert!(ui.find("Fixed Color").is_ok());
        assert!(ui.find("Apply to Keyboard").is_ok());
    }
    for (nav_label, expected_screen, expected_text) in [
        ("Per-Key RGB", Screen::PerKeyRgb, "Quick Zones"),
        ("Key Bindings", Screen::KeyBindings, "Key Bindings & Fn"),
        ("Macros", Screen::Macros, "Macro Editor"),
    ] {
        click_and_apply(&mut app, nav_label);
        assert_eq!(app.screen(), expected_screen);
        let mut ui = simulator_for(&app);
        assert!(
            ui.find(expected_text).is_ok(),
            "expected English label {expected_text:?} on {expected_screen:?}"
        );
    }
    assert!(app.draft().is_dirty());

    // Switch back to Português (BR)
    click_and_apply(&mut app, "Settings");
    click_and_apply(&mut app, "Português (BR)");
    assert!(app.draft().is_dirty());
    let reloaded2 = ProfileStore::open(dir.path()).unwrap();
    assert_eq!(reloaded2.state().locale, Some(Locale::PtBr));
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Iluminação").is_ok());
        assert!(ui.find("Configurações").is_ok());
        assert!(ui.find("Hardware & Diagnóstico").is_ok());
        assert!(ui.find("Preferências do App").is_ok());
    }

    app.hardware().shutdown();
}

#[test]
fn live_preview_toggle_persists_to_state_json_and_config_path_is_copyable() {
    let dir = TempDir::new().unwrap();
    let mut store = ProfileStore::open(dir.path()).unwrap();
    store.set_locale(Some(Locale::PtBr)).unwrap();

    let mock = MockHidTransport::connected_hailstorm("/dev/hidraw6");
    let observer = mock.observer();
    let (hotplug, _hp_ctrl) = MockHotplug::new();
    let handle = HardwareWorker::spawn(mock, NoopClock::new(0x0022), hotplug);

    let mut app = App::new(store, handle);
    pump_until(&mut app, |ev| {
        matches!(
            ev,
            HardwareEvent::ConnectionChanged(HardwareConnection::Connected(_))
        )
    });

    click_and_apply(&mut app, "Configurações");

    // Config directory path is displayed read-only and copyable
    let expected_path = dir.path().display().to_string();
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find(expected_path.as_str()).is_ok());
        assert!(ui.find("Copiar caminho").is_ok());
        assert!(ui.find("Ativada").is_ok());
    }
    click_id_and_apply(&mut app, SETTINGS_COPY_PATH_ID);
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Caminho copiado").is_ok());
    }

    // Toggle Live Preview OFF -> persists immediately to state.json and updates telemetry card
    click_id_and_apply(&mut app, SETTINGS_LIVE_PREVIEW_ID);
    assert!(
        !ProfileStore::open(dir.path())
            .unwrap()
            .state()
            .live_preview_enabled
    );
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Desativada").is_ok());
    }

    // Editing Lighting on Screen 1 now sends zero 0x07 Live Preview packets
    let reports_before = observer.recorded_reports().len();
    click_and_apply(&mut app, "Iluminação");
    click_and_apply(&mut app, "Radar");
    assert_eq!(
        app.hardware().recv_event_timeout(Duration::from_millis(40)),
        None
    );
    assert_eq!(observer.recorded_reports().len(), reports_before);

    // Toggle Live Preview back ON -> persists true and resumes immediate 0x07 previews
    click_and_apply(&mut app, "Configurações");
    click_id_and_apply(&mut app, SETTINGS_LIVE_PREVIEW_ID);
    assert!(
        ProfileStore::open(dir.path())
            .unwrap()
            .state()
            .live_preview_enabled
    );
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Ativada").is_ok());
    }

    click_and_apply(&mut app, "Iluminação");
    click_and_apply(&mut app, "Neon");
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
    assert_eq!(observer.recorded_reports().len(), reports_before + 1);
    assert_eq!(
        observer.recorded_reports().last().unwrap()[6],
        LightingEffect::Neon.wire_id()
    );

    app.hardware().shutdown();
}

#[test]
fn factory_reset_is_confirmation_gated_writes_exact_baseline_preserves_storage_and_sets_out_of_sync()
 {
    let dir = TempDir::new().unwrap();
    let mut store = ProfileStore::open(dir.path()).unwrap();
    store.set_locale(Some(Locale::PtBr)).unwrap();
    let profile_id = store.active_profile().id;

    let mock = MockHidTransport::connected_hailstorm("/dev/hidraw6");
    let observer = mock.observer();
    let (hotplug, _hp_ctrl) = MockHotplug::new();
    let handle = HardwareWorker::spawn(mock, NoopClock::new(0x7788), hotplug);

    let mut app = App::new(store, handle);
    pump_until(&mut app, |ev| {
        matches!(
            ev,
            HardwareEvent::ConnectionChanged(HardwareConnection::Connected(_))
        )
    });

    // Customize & Apply active Profile so Sync State starts at Synced
    click_and_apply(&mut app, "Neon");
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
    click_and_apply(&mut app, "Aplicar no Teclado");
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::ApplySucceeded));
    assert_eq!(app.sync_state(), SyncState::Synced);

    // Snapshot all host storage files before Factory Reset
    let state_before = fs::read_to_string(dir.path().join("state.json")).unwrap();
    let macros_before = fs::read_to_string(dir.path().join("macros.json")).unwrap();
    let profile_path = dir
        .path()
        .join("profiles")
        .join(format!("{profile_id}.json"));
    let profile_before = fs::read_to_string(&profile_path).unwrap();
    let packets_before_reset = observer.recorded_reports().len();

    // Go to Settings and click "Reset de Fábrica" -> opens confirmation modal, sends ZERO packets
    click_and_apply(&mut app, "Configurações");
    click_factory_reset(&mut app);
    assert!(app.is_factory_reset_modal_open());
    assert_eq!(observer.recorded_reports().len(), packets_before_reset);
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Confirmar Reset de Fábrica").is_ok());
        assert!(ui.find("Cancelar").is_ok());
        assert!(ui.find("Restaurar teclado").is_ok());
    }

    // Cancel closes modal with zero packets sent
    click_and_apply(&mut app, "Cancelar");
    assert!(!app.is_factory_reset_modal_open());
    assert_eq!(observer.recorded_reports().len(), packets_before_reset);

    // Esc also closes modal with zero packets sent
    click_factory_reset(&mut app);
    assert!(app.is_factory_reset_modal_open());
    let _ = app.update(Message::Shortcut(Shortcut::Escape));
    assert!(!app.is_factory_reset_modal_open());
    assert_eq!(observer.recorded_reports().len(), packets_before_reset);

    // Confirm Factory Reset -> writes exact 71-packet factory baseline
    click_factory_reset(&mut app);
    click_and_apply(&mut app, "Restaurar teclado");
    assert!(!app.is_factory_reset_modal_open());

    pump_until(&mut app, |ev| {
        matches!(ev, HardwareEvent::FactoryResetSucceeded)
    });

    // Sync State transitions to OutOfSync
    assert_eq!(app.sync_state(), SyncState::OutOfSync);
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Não sincronizado").is_ok());
    }

    // Verify exact 71-packet Factory Reset wire sequence
    let all_reports = observer.recorded_reports();
    let reset_pkts = &all_reports[packets_before_reset..];
    assert_eq!(reset_pkts.len(), 71);
    // 1x 0x07 Wave baseline
    assert_eq!(reset_pkts[0][1], Opcode::Lighting.wire_byte());
    assert_eq!(reset_pkts[0][6], LightingEffect::Wave.wire_id());
    assert_eq!(reset_pkts[0][7], 3);
    assert_eq!(reset_pkts[0][8], 2);
    assert_eq!(reset_pkts[0][16], 1);
    assert_eq!(&reset_pkts[0][62..64], &[0x77, 0x88]);
    // 20x 0x18 (10 Base + 10 FN)
    assert!(
        reset_pkts[1..11]
            .iter()
            .all(|p| p[1] == Opcode::LayerBindings.wire_byte() && p[2] == 0x00)
    );
    assert!(
        reset_pkts[11..21]
            .iter()
            .all(|p| p[1] == Opcode::LayerBindings.wire_byte() && p[2] == 0x02)
    );
    // 50x 0x19 zero-clears (slots 0..=9)
    assert!(
        reset_pkts[21..71]
            .iter()
            .all(|p| p[1] == Opcode::Macro.wire_byte() && p[6..].iter().all(|&b| b == 0))
    );

    // Host storage and in-memory Draft are 100% untouched byte-for-byte
    assert_eq!(
        fs::read_to_string(dir.path().join("state.json")).unwrap(),
        state_before
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("macros.json")).unwrap(),
        macros_before
    );
    assert_eq!(fs::read_to_string(&profile_path).unwrap(), profile_before);
    assert_eq!(app.draft().working().lighting.effect, LightingEffect::Neon);
    assert!(!app.draft().is_dirty());

    // Make an unsaved dirty Draft edit, then hit mid-reset I/O failure + Retry ->
    // recovers without touching disk OR discarding the dirty Draft.
    click_and_apply(&mut app, "Iluminação");
    click_and_apply(&mut app, "Radar");
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
    assert!(app.draft().is_dirty());

    click_and_apply(&mut app, "Configurações");
    observer.fail_next_write("EIO: reset bump");
    click_factory_reset(&mut app);
    click_and_apply(&mut app, "Restaurar teclado");
    pump_until(&mut app, |ev| {
        matches!(ev, HardwareEvent::FactoryResetFailed { .. })
    });
    assert!(!observer.is_open());
    assert!(app.error_banner().is_some());
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Tentar novamente").is_ok());
    }

    click_and_apply(&mut app, "Tentar novamente");
    pump_until(&mut app, |ev| {
        matches!(ev, HardwareEvent::FactoryResetSucceeded)
    });
    assert!(observer.is_open());
    assert_eq!(app.sync_state(), SyncState::OutOfSync);
    assert!(app.error_banner().is_none());
    assert_eq!(app.draft().working().lighting.effect, LightingEffect::Radar);
    assert!(app.draft().is_dirty());
    assert_eq!(
        fs::read_to_string(dir.path().join("state.json")).unwrap(),
        state_before
    );
    assert_eq!(fs::read_to_string(&profile_path).unwrap(), profile_before);

    app.hardware().shutdown();
}

fn click_factory_reset(app: &mut App) {
    let mut ui = simulator_for(app);
    scroll_inspector(&mut ui, DEFAULT_SIZE, -200.0);
    ui.click("Reset de Fábrica")
        .unwrap_or_else(|e| panic!("failed to click \"Reset de Fábrica\": {e:?}"));
    let msgs: Vec<Message> = ui.into_messages().collect();
    for msg in msgs {
        let _ = app.update(msg);
    }
}

fn assert_button_locked(app: &App, label: &str) {
    let mut ui = simulator_for(app);
    assert!(
        ui.find(label).is_ok(),
        "expected locked button label {label:?} to remain visible"
    );
    let msgs: Vec<Message> = match ui.click(label) {
        Ok(_) => ui.into_messages().collect(),
        Err(_) => Vec::new(),
    };
    assert!(
        msgs.is_empty(),
        "expected clicking locked button {label:?} during Factory Reset to emit zero messages, got {msgs:?}"
    );
}

#[test]
fn factory_reset_blocks_window_close_for_clean_and_dirty_drafts() {
    let win_id = window::Id::unique();

    // Clean Draft
    {
        let (_dir, mut app, _observer, _clock) = setup_connected_app_with_store(0x8801, |_| {});
        click_and_apply(&mut app, "Configurações");
        click_factory_reset(&mut app);
        click_and_apply(&mut app, "Restaurar teclado");
        assert!(app.is_factory_resetting());
        assert!(!app.is_applying());

        assert_eq!(app.update(Message::WindowCloseRequested(win_id)).units(), 0);
        assert!(!app.is_closing());
        assert!(!app.is_close_modal_open());

        pump_until(&mut app, |ev| {
            matches!(ev, HardwareEvent::FactoryResetSucceeded)
        });
        assert!(!app.is_factory_resetting());
        assert_eq!(app.update(Message::WindowCloseRequested(win_id)).units(), 1);
        assert!(app.is_closing());
        app.hardware().shutdown();
    }

    // Dirty Draft
    {
        let (_dir, mut app, _observer, _clock) = setup_connected_app_with_store(0x8802, |_| {});
        click_and_apply(&mut app, "Neon");
        pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
        assert!(app.draft().is_dirty());

        click_and_apply(&mut app, "Configurações");
        click_factory_reset(&mut app);
        click_and_apply(&mut app, "Restaurar teclado");
        assert!(app.is_factory_resetting());

        assert_eq!(app.update(Message::WindowCloseRequested(win_id)).units(), 0);
        assert!(!app.is_closing());
        assert!(!app.is_close_modal_open());

        pump_until(&mut app, |ev| {
            matches!(ev, HardwareEvent::FactoryResetSucceeded)
        });
        assert_eq!(app.update(Message::WindowCloseRequested(win_id)).units(), 0);
        assert!(app.is_close_modal_open());
        app.hardware().shutdown();
    }
}

#[test]
fn factory_reset_locks_per_key_passive_banner_and_inspector() {
    let (_dir, mut app, observer, _clock) = setup_connected_app_with_store(0x8803, |_| {});

    // Trigger a FactoryResetFailed so the retry banner is available on Screen 2
    click_and_apply(&mut app, "Configurações");
    observer.fail_next_write("EIO: simulated reset failure");
    click_factory_reset(&mut app);
    click_and_apply(&mut app, "Restaurar teclado");
    pump_until(&mut app, |ev| {
        matches!(ev, HardwareEvent::FactoryResetFailed { .. })
    });
    assert_eq!(app.draft().working().lighting.effect, LightingEffect::Wave);

    // Navigate to Screen 2 and trigger Factory Reset retry directly on Screen 2
    click_and_apply(&mut app, "RGB per-key");
    click_and_apply(&mut app, "Tentar novamente");
    assert!(app.is_factory_resetting());
    assert!(!app.is_applying());

    // Passive banner activation button and Screen 2 inspector controls are all locked
    assert_button_locked(&app, "Ativar Personalizado");
    assert_button_locked(&app, "Limpar");
    assert_button_locked(&app, "Aplicar em Tudo");
    assert_button_locked(&app, "WASD");
    assert_eq!(app.draft().working().lighting.effect, LightingEffect::Wave);
    assert!(app.stage_selection().is_empty());

    pump_until(&mut app, |ev| {
        matches!(ev, HardwareEvent::FactoryResetSucceeded)
    });
    assert!(!app.is_factory_resetting());

    // Recovery: controls become interactive again once Factory Reset completes
    click_and_apply(&mut app, "Ativar Personalizado");
    assert_eq!(
        app.draft().working().lighting.effect,
        LightingEffect::Custom
    );

    app.hardware().shutdown();
}

#[test]
fn factory_reset_locks_key_bindings_inspector_and_blocks_zero_fn_retry_confirm() {
    let (_dir, mut app, observer, _clock) = setup_connected_app_with_store(0x8804, |store| {
        let mut active = store.active_profile().clone();
        active
            .layers
            .set_binding(Layer::Base, PhysicalKey::Fn, KeyBinding::Disabled)
            .unwrap();
        store.save_profile(&active).unwrap();
    });
    assert!(!app.draft().working().layers.has_base_fn_binding());

    // 1. Fail a Factory Reset, navigate to Screen 3, and retry Factory Reset -> inspector locked
    click_and_apply(&mut app, "Configurações");
    observer.fail_next_write("EIO: reset bump");
    click_factory_reset(&mut app);
    click_and_apply(&mut app, "Restaurar teclado");
    pump_until(&mut app, |ev| {
        matches!(ev, HardwareEvent::FactoryResetFailed { .. })
    });

    click_and_apply(&mut app, "Remapeamento");
    click_and_apply(&mut app, "Tentar novamente");
    assert!(app.is_factory_resetting());
    assert_button_locked(&app, "Camada FN");
    assert_eq!(app.key_bindings().active_layer(), Layer::Base);

    pump_until(&mut app, |ev| {
        matches!(ev, HardwareEvent::FactoryResetSucceeded)
    });
    assert!(!app.is_factory_resetting());
    let _ = app.update(Message::KeyBindings(KeyBindingsEvent::SelectLayer(
        Layer::Fn,
    )));
    assert_eq!(app.key_bindings().active_layer(), Layer::Fn);

    // 2. Open ZeroFnApply(Retry) after ApplyFailed, then enter active Factory Reset:
    //    ConfirmZeroFnApply must NOT start an Apply during Factory Reset.
    observer.fail_next_write("EIO: apply bump");
    click_and_apply(&mut app, "Aplicar no Teclado");
    click_and_apply(&mut app, "Aplicar mesmo assim");
    pump_until(&mut app, |ev| {
        matches!(ev, HardwareEvent::ApplyFailed { .. })
    });
    click_and_apply(&mut app, "Tentar novamente");
    assert!(app.is_zero_fn_modal_open());

    let _ = app.update(Message::HardwareEvent(HardwareEvent::FactoryResetStarted));
    assert!(app.is_factory_resetting());
    let _ = app.update(Message::ConfirmZeroFnApply);
    assert!(!app.is_zero_fn_modal_open());
    assert!(!app.is_applying());
    assert!(app.is_factory_resetting());

    app.hardware().shutdown();
}

#[test]
fn factory_reset_stops_macro_recording_locks_inspector_and_ignores_recorded_keys() {
    let (_dir, mut app, observer, _clock) = setup_connected_app_with_store(0x8805, |_| {});

    // Fail a Factory Reset so retry banner is available on Screen 4
    click_and_apply(&mut app, "Configurações");
    observer.fail_next_write("EIO: macro screen reset bump");
    click_factory_reset(&mut app);
    click_and_apply(&mut app, "Restaurar teclado");
    pump_until(&mut app, |ev| {
        matches!(ev, HardwareEvent::FactoryResetFailed { .. })
    });

    // Navigate to Screen 4, create a Macro draft, and start recording
    click_and_apply(&mut app, "Macros");
    click_and_apply(&mut app, "+ Nova");
    click_and_apply(&mut app, "Gravar");
    assert!(app.macros().is_recording());

    // Trigger Factory Reset retry from Screen 4 -> recording stops and inspector locks
    click_and_apply(&mut app, "Tentar novamente");
    assert!(app.is_factory_resetting());
    assert!(!app.is_applying());
    assert!(!app.macros().is_recording());

    assert_button_locked(&app, "Gravar");
    assert_button_locked(&app, "+ Nova");

    // Injected recorded key event during active Factory Reset is ignored
    let _ = app.update(Message::Macros(MacrosEvent::RecordedKey {
        usage: 0x04,
        pressed: true,
        consumed: false,
    }));
    assert!(app.macros().working().unwrap().events.is_empty());

    pump_until(&mut app, |ev| {
        matches!(ev, HardwareEvent::FactoryResetSucceeded)
    });
    assert!(!app.is_factory_resetting());

    // Recovery: recording works again once Factory Reset completes
    click_and_apply(&mut app, "Gravar");
    assert!(app.macros().is_recording());

    app.hardware().shutdown();
}
