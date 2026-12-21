use std::time::Duration;

use hhailstorm_core::domain::{
    ColorMode, KeyBinding, Layer, Lighting, LightingEffect, MouseAction, Profile, RgbColor,
};
use hhailstorm_core::matrix::{PhysicalKey, UNUSED_SLOTS};
use hhailstorm_core::protocol::{LAYER_PACKETS_PER_LAYER, LAYER_TOTAL_PACKETS, Opcode};
use hhailstorm_hid::mock::{MockHidTransport, MockHotplug, NoopClock};
use hhailstorm_hid::session::KeyboardSession;
use hhailstorm_hid::transport::{HardwareConnection, HidError, HidTransport, UdevDiagnostic};
use hhailstorm_hid::worker::{HardwareEvent, HardwareWorker, LIVE_PREVIEW_DEBOUNCE, PreviewMode};

#[test]
fn probe_drains_input_and_parses_firmware_and_effects_replies() {
    let mock = MockHidTransport::connected_hailstorm("/dev/hidraw6");
    let observer = mock.observer();
    observer.push_stale_input([0x01; 64]);
    observer.push_stale_input([0x02; 64]);

    let mut session = KeyboardSession::new(mock, NoopClock::new(0x1234));
    let info = session.probe().expect("probe succeeds");

    assert_eq!(info.path, "/dev/hidraw6");
    assert_eq!(info.firmware.raw_csv, "WM32W5152,01,KB,EZ,MK69_JLRGB,1.04");
    assert_eq!(info.firmware.version.as_deref(), Some("1.04"));
    assert_eq!(info.capabilities.effects.len(), 14);
    assert_eq!(info.capabilities.speed_steps, 4);
    assert_eq!(info.capabilities.bright_steps, 4);

    let written = observer.recorded_reports();
    assert_eq!(written.len(), 2);
    assert_eq!(written[0][1], Opcode::FirmwareQuery.wire_byte());
    assert_eq!(written[1][1], Opcode::EffectsQuery.wire_byte());
    assert!(observer.drain_count() >= 2);
    assert!(observer.is_open());
}

#[test]
fn probe_and_apply_immediately_close_handle_on_error() {
    let mock = MockHidTransport::connected_hailstorm("/dev/hidraw6");
    let observer = mock.observer();
    observer.fail_next_write("EIO: USB disconnect");

    let mut session = KeyboardSession::new(mock, NoopClock::new(0x0042));
    let err = session.probe().expect_err("write failure must error");
    assert!(matches!(err, HidError::Io(_)));
    assert!(!observer.is_open(), "handle MUST be closed on error");
    assert!(observer.close_count() >= 1);

    // Now probe succeeds, then apply fails mid-write -> handle closes immediately
    let mock2 = MockHidTransport::connected_hailstorm("/dev/hidraw6");
    let observer2 = mock2.observer();
    let mut session2 = KeyboardSession::new(mock2, NoopClock::new(0x0042));
    session2.probe().expect("probe ok");
    assert!(observer2.is_open());

    observer2.fail_next_write("ENODEV");
    let err2 = session2
        .apply_lighting(&Lighting::factory_default())
        .expect_err("apply failure must error");
    assert!(matches!(err2, HidError::Io(_)));
    assert!(!observer2.is_open(), "handle MUST be closed on apply error");
}

#[test]
fn permission_denied_is_distinct_from_disconnected() {
    let mock = MockHidTransport::permission_denied("/dev/hidraw6");
    let mut session = KeyboardSession::new(mock, NoopClock::new(0));

    let err = session.probe().expect_err("expected EACCES");
    assert!(matches!(
        err,
        HidError::PermissionDenied(UdevDiagnostic { ref device_path, .. }) if device_path == "/dev/hidraw6"
    ));
}

#[test]
fn hardware_worker_probes_and_applies_0x07_lighting_deterministically() {
    let mock = MockHidTransport::connected_hailstorm("/dev/hidraw6");
    let observer = mock.observer();
    let (hotplug, _hp_ctrl) = MockHotplug::new();
    let handle = HardwareWorker::spawn(mock, NoopClock::new(0x2233), hotplug);

    handle.probe();
    let ev1 = handle
        .recv_event_timeout(Duration::from_secs(2))
        .expect("probe event");
    assert!(matches!(
        ev1,
        HardwareEvent::ConnectionChanged(HardwareConnection::Connected(ref info))
            if info.firmware.version.as_deref() == Some("1.04")
    ));

    let lighting = Lighting {
        effect: LightingEffect::Neon,
        brightness: 4,
        speed: 1,
        color_mode: ColorMode::Fixed,
        color: RgbColor::new(0xA8, 0x55, 0xF7),
        per_key: Default::default(),
    };
    handle.apply_lighting(lighting);

    let ev2 = handle
        .recv_event_timeout(Duration::from_secs(2))
        .expect("apply started");
    assert!(matches!(ev2, HardwareEvent::ApplyStarted));

    let ev3 = handle
        .recv_event_timeout(Duration::from_secs(2))
        .expect("apply succeeded");
    assert!(matches!(ev3, HardwareEvent::ApplySucceeded));

    let packets = observer.recorded_reports();
    assert_eq!(packets.len(), 3); // 0x0D, 0x0A, 0x07
    let p07 = packets[2];
    assert_eq!(p07[0], 0x01);
    assert_eq!(p07[1], 0x07);
    assert_eq!(p07[6], 3); // Neon
    assert_eq!(p07[7], 4); // bright
    assert_eq!(p07[8], 1); // speed
    assert_eq!(&p07[9..12], &[0xA8, 0x55, 0xF7]);
    assert_eq!(p07[12], 0x00); // dir = 0
    assert_eq!(p07[14], 0x01); // on = 1
    assert_eq!(p07[16], 0x00); // colourful = 0 (Fixed)
    assert_eq!(&p07[62..64], &[0x22, 0x33]); // deterministic clock

    handle.shutdown();
}

#[test]
fn live_preview_sends_immediately_on_discrete_clicks_and_debounces_drags() {
    let mock = MockHidTransport::connected_hailstorm("/dev/hidraw6");
    let observer = mock.observer();
    let clock = NoopClock::new(0x1122);
    let (hotplug, _hp_ctrl) = MockHotplug::new();
    let handle = HardwareWorker::spawn(mock, clock.clone(), hotplug);

    handle.probe();
    assert!(matches!(
        handle.recv_event_timeout(Duration::from_secs(2)),
        Some(HardwareEvent::ConnectionChanged(
            HardwareConnection::Connected(_)
        ))
    ));

    // Discrete click sends standalone 0x07 immediately
    let mut discrete = Lighting::factory_default();
    discrete.effect = LightingEffect::Radar;
    handle.preview_lighting(discrete.clone(), PreviewMode::Immediate);
    assert_eq!(
        handle.recv_event_timeout(Duration::from_secs(2)),
        Some(HardwareEvent::LivePreviewSent)
    );
    let packets = observer.recorded_reports();
    assert_eq!(packets.len(), 3); // 0x0D, 0x0A, immediate 0x07
    assert_eq!(packets[2][1], Opcode::Lighting.wire_byte());
    assert_eq!(packets[2][6], LightingEffect::Radar.wire_id());

    // Rapid drag updates coalesce and wait for 90 ms debounce
    for bright in [1u8, 2, 4] {
        let mut drag = discrete.clone();
        drag.brightness = bright;
        handle.preview_lighting(drag, PreviewMode::Debounced);
    }

    // Advance 89 ms -> debounce has NOT fired yet
    clock.advance(LIVE_PREVIEW_DEBOUNCE - Duration::from_millis(1));
    assert_eq!(handle.recv_event_timeout(Duration::from_millis(30)), None);
    assert_eq!(observer.recorded_reports().len(), 3);

    // Advance final 1 ms -> fires exactly once with final brightness = 4
    clock.advance(Duration::from_millis(1));
    assert_eq!(
        handle.recv_event_timeout(Duration::from_secs(2)),
        Some(HardwareEvent::LivePreviewSent)
    );
    let packets = observer.recorded_reports();
    assert_eq!(packets.len(), 4);
    assert_eq!(packets[3][1], Opcode::Lighting.wire_byte());
    assert_eq!(packets[3][7], 4);

    handle.shutdown();
}

#[test]
fn apply_and_disconnect_immediately_cancel_pending_debounced_preview() {
    let mock = MockHidTransport::connected_hailstorm("/dev/hidraw6");
    let observer = mock.observer();
    let clock = NoopClock::new(0x3344);
    let (hotplug, hp_ctrl) = MockHotplug::new();
    let handle = HardwareWorker::spawn(mock, clock.clone(), hotplug);

    handle.probe();
    assert!(matches!(
        handle.recv_event_timeout(Duration::from_secs(2)),
        Some(HardwareEvent::ConnectionChanged(
            HardwareConnection::Connected(_)
        ))
    ));

    // Queue debounced preview (brightness 1), then immediately Apply (brightness 4)
    let mut queued = Lighting::factory_default();
    queued.brightness = 1;
    handle.preview_lighting(queued, PreviewMode::Debounced);

    let mut applied = Lighting::factory_default();
    applied.brightness = 4;
    handle.apply_lighting(applied);

    assert_eq!(
        handle.recv_event_timeout(Duration::from_secs(2)),
        Some(HardwareEvent::ApplyStarted)
    );
    assert_eq!(
        handle.recv_event_timeout(Duration::from_secs(2)),
        Some(HardwareEvent::ApplySucceeded)
    );

    // Advancing clock past debounce must NOT send the cancelled preview
    clock.advance(Duration::from_millis(200));
    assert_eq!(handle.recv_event_timeout(Duration::from_millis(30)), None);
    let packets = observer.recorded_reports();
    assert_eq!(packets.len(), 3); // 0x0D, 0x0A, Apply 0x07 only
    assert_eq!(packets[2][7], 4);

    // Now queue another debounced preview, then unplug via hotplug
    let mut queued2 = Lighting::factory_default();
    queued2.brightness = 2;
    handle.preview_lighting(queued2, PreviewMode::Debounced);

    observer.set_disconnected();
    hp_ctrl.emit_removed(Some("/dev/hidraw6".to_string()));
    assert_eq!(
        handle.recv_event_timeout(Duration::from_secs(2)),
        Some(HardwareEvent::ConnectionChanged(
            HardwareConnection::Disconnected
        ))
    );
    assert!(!observer.is_open(), "disconnect MUST close HID handle");

    clock.advance(Duration::from_millis(200));
    assert_eq!(handle.recv_event_timeout(Duration::from_millis(30)), None);
    assert_eq!(
        observer.recorded_reports().len(),
        3,
        "cancelled preview must never write after disconnect"
    );

    handle.shutdown();
}

#[test]
fn hotplug_ignores_unrelated_remove_and_probes_on_reconnect_without_auto_applying() {
    let mock = MockHidTransport::connected_hailstorm("/dev/hidraw6");
    let observer = mock.observer();
    let (hotplug, hp_ctrl) = MockHotplug::new();
    let handle = HardwareWorker::spawn(mock, NoopClock::new(0x0001), hotplug);

    handle.probe();
    assert!(matches!(
        handle.recv_event_timeout(Duration::from_secs(2)),
        Some(HardwareEvent::ConnectionChanged(
            HardwareConnection::Connected(ref info)
        )) if info.firmware.version.as_deref() == Some("1.04")
    ));

    // Unrelated hidraw device removal must NOT disconnect our keyboard
    hp_ctrl.emit_removed(Some("/dev/hidraw2".to_string()));
    assert_eq!(handle.recv_event_timeout(Duration::from_millis(40)), None);
    assert!(observer.is_open());

    // Actual keyboard removal closes handle and emits Disconnected
    observer.set_disconnected();
    hp_ctrl.emit_removed(Some("/dev/hidraw6".to_string()));
    assert_eq!(
        handle.recv_event_timeout(Duration::from_secs(2)),
        Some(HardwareEvent::ConnectionChanged(
            HardwareConnection::Disconnected
        ))
    );
    assert!(!observer.is_open());

    // Replugging with updated firmware automatically probes 0x0D/0x0A only (no 0x07 write)
    observer.set_firmware_csv("WM32W5152,01,KB,EZ,MK69_JLRGB,1.05");
    observer.set_connected("/dev/hidraw7");
    hp_ctrl.emit_added(Some("/dev/hidraw7".to_string()));

    let reconnected = handle
        .recv_event_timeout(Duration::from_secs(2))
        .expect("reconnect event");
    assert!(matches!(
        reconnected,
        HardwareEvent::ConnectionChanged(HardwareConnection::Connected(ref info))
            if info.path == "/dev/hidraw7" && info.firmware.version.as_deref() == Some("1.05")
    ));

    let packets = observer.recorded_reports();
    assert_eq!(packets.len(), 4); // 2x (0x0D, 0x0A), zero auto-apply writes
    assert!(packets.iter().all(|p| p[1] != Opcode::Lighting.wire_byte()));

    handle.shutdown();
}

#[test]
fn dropping_last_hardware_handle_shuts_down_worker_and_closes_hid_handle() {
    let mock = MockHidTransport::connected_hailstorm("/dev/hidraw6");
    let observer = mock.observer();
    let (hotplug, _hp_ctrl) = MockHotplug::new();
    let handle = HardwareWorker::spawn(mock, NoopClock::new(0x0001), hotplug);

    handle.probe();
    assert!(matches!(
        handle.recv_event_timeout(Duration::from_secs(2)),
        Some(HardwareEvent::ConnectionChanged(
            HardwareConnection::Connected(_)
        ))
    ));
    assert!(observer.is_open());

    // Dropping without calling .shutdown() must still close the HID handle cleanly
    drop(handle);

    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    while observer.is_open() && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        !observer.is_open(),
        "dropping last HardwareHandle must shut down worker and close HID handle"
    );
}

#[test]
fn retry_apply_reopens_after_mid_apply_failure() {
    let mock = MockHidTransport::connected_hailstorm("/dev/hidraw6");
    let observer = mock.observer();
    let (hotplug, _hp_ctrl) = MockHotplug::new();
    let handle = HardwareWorker::spawn(mock, NoopClock::new(0x0007), hotplug);

    handle.probe();
    assert!(matches!(
        handle.recv_event_timeout(Duration::from_secs(2)),
        Some(HardwareEvent::ConnectionChanged(
            HardwareConnection::Connected(_)
        ))
    ));

    let mut lighting = Lighting::factory_default();
    lighting.effect = LightingEffect::Static;
    observer.fail_next_write("EIO: transient USB reset");
    handle.apply_lighting(lighting.clone());

    assert_eq!(
        handle.recv_event_timeout(Duration::from_secs(2)),
        Some(HardwareEvent::ApplyStarted)
    );
    assert!(matches!(
        handle.recv_event_timeout(Duration::from_secs(2)),
        Some(HardwareEvent::ApplyFailed {
            connection: HardwareConnection::Disconnected,
            ..
        })
    ));
    assert!(
        !observer.is_open(),
        "handle must be closed after ApplyFailed"
    );

    // RetryApply re-probes and completes Apply cleanly
    handle.retry_apply_lighting(lighting);
    assert_eq!(
        handle.recv_event_timeout(Duration::from_secs(2)),
        Some(HardwareEvent::ApplyStarted)
    );
    assert!(matches!(
        handle.recv_event_timeout(Duration::from_secs(2)),
        Some(HardwareEvent::ConnectionChanged(
            HardwareConnection::Connected(_)
        ))
    ));
    assert_eq!(
        handle.recv_event_timeout(Duration::from_secs(2)),
        Some(HardwareEvent::ApplySucceeded)
    );
    assert!(observer.is_open());

    handle.shutdown();
}

#[test]
fn mock_transport_respects_positive_timeout_invariant() {
    let mut mock = MockHidTransport::connected_hailstorm("/dev/hidraw6");
    mock.detect_and_open().unwrap();
    assert!(matches!(
        mock.read_report(Duration::ZERO),
        Err(HidError::InvalidTimeout(_))
    ));
    assert!(matches!(
        mock.read_report(Duration::from_millis(301)),
        Err(HidError::InvalidTimeout(_))
    ));
}

#[test]
fn apply_profile_writes_base_then_fn_layer_with_10ms_pacing_and_drains_20_queued_reports() {
    let mock = MockHidTransport::connected_hailstorm("/dev/hidraw6");
    let observer = mock.observer();
    let clock = NoopClock::new(0x1234);
    let mut session = KeyboardSession::new(mock, clock.clone());
    session.probe().expect("probe ok");

    let mut profile = Profile::factory_default("Dev");
    profile
        .layers
        .set_binding(Layer::Base, PhysicalKey::CapsLock, KeyBinding::Fn)
        .unwrap();
    profile
        .layers
        .set_binding(
            Layer::Fn,
            PhysicalKey::L,
            KeyBinding::Mouse {
                action: MouseAction::WheelUp,
            },
        )
        .unwrap();

    session.apply_profile(&profile).expect("apply_profile ok");

    let packets = observer.recorded_reports();
    // 2 probe (0x0D, 0x0A) + 1 lighting (0x07) + 20 layer bindings (0x18)
    assert_eq!(packets.len(), 2 + 1 + LAYER_TOTAL_PACKETS);
    assert_eq!(packets[2][1], Opcode::Lighting.wire_byte());

    let layer_pkts = &packets[3..];
    assert_eq!(layer_pkts.len(), LAYER_TOTAL_PACKETS);
    for (i, pkt) in layer_pkts.iter().enumerate() {
        assert_eq!(pkt[0], 0x01);
        assert_eq!(pkt[1], Opcode::LayerBindings.wire_byte());
        let expected_layer = if i < LAYER_PACKETS_PER_LAYER {
            0x00
        } else {
            0x02
        };
        assert_eq!(pkt[2], expected_layer);
        assert_eq!(pkt[4], (i % LAYER_PACKETS_PER_LAYER) as u8);
    }

    // 30 ms after 0x07 + 20 x 10 ms pacing for 0x18
    let sleeps = clock.recorded_sleeps();
    assert_eq!(sleeps.len(), 1 + LAYER_TOTAL_PACKETS);
    assert_eq!(sleeps[0], Duration::from_millis(30));
    assert!(
        sleeps[1..].iter().all(|&d| d == Duration::from_millis(10)),
        "expected 20 x 10ms sleeps, got {sleeps:?}"
    );

    // Mandatory post-0x18 drain cleared all 20 simulated unread 0x18 input reports
    assert_eq!(observer.pending_stale_inputs_len(), 0);
    assert_eq!(observer.total_drained_reports(), LAYER_TOTAL_PACKETS);
}

#[test]
fn apply_profile_closes_handle_on_mid_layer_write_error() {
    let mock = MockHidTransport::connected_hailstorm("/dev/hidraw6");
    let observer = mock.observer();
    let mut session = KeyboardSession::new(mock, NoopClock::new(0x0042));
    session.probe().expect("probe ok");

    // Fail on the 5th write from now (0x07 + 4 layer packets succeed, 5th fails)
    observer.fail_write_after(5, "EIO: disconnect mid-0x18");
    let err = session
        .apply_profile(&Profile::factory_default("Padrão"))
        .expect_err("mid-layer error must fail");
    assert!(matches!(err, HidError::Io(_)));
    assert!(!observer.is_open(), "handle MUST close on mid-0x18 error");
}

#[test]
fn hardware_worker_applies_full_profile_and_drains_queued_0x18_reports() {
    let mock = MockHidTransport::connected_hailstorm("/dev/hidraw6");
    let observer = mock.observer();
    let clock = NoopClock::new(0x5566);
    let (hotplug, _hp_ctrl) = MockHotplug::new();
    let handle = HardwareWorker::spawn(mock, clock, hotplug);

    handle.probe();
    assert!(matches!(
        handle.recv_event_timeout(Duration::from_secs(2)),
        Some(HardwareEvent::ConnectionChanged(
            HardwareConnection::Connected(_)
        ))
    ));

    let mut profile = Profile::factory_default("KeyBindings");
    profile
        .layers
        .set_binding(Layer::Base, PhysicalKey::CapsLock, KeyBinding::Fn)
        .unwrap();
    handle.apply_profile(profile);

    assert_eq!(
        handle.recv_event_timeout(Duration::from_secs(2)),
        Some(HardwareEvent::ApplyStarted)
    );
    assert_eq!(
        handle.recv_event_timeout(Duration::from_secs(2)),
        Some(HardwareEvent::ApplySucceeded)
    );

    let packets = observer.recorded_reports();
    assert_eq!(packets.len(), 2 + 1 + LAYER_TOTAL_PACKETS);
    assert_eq!(observer.pending_stale_inputs_len(), 0);
    assert_eq!(observer.total_drained_reports(), LAYER_TOTAL_PACKETS);

    handle.shutdown();
}

#[test]
fn custom_lighting_preview_and_apply_write_eight_0x09_then_0x07_custom_with_ms_zero() {
    let mock = MockHidTransport::connected_hailstorm("/dev/hidraw6");
    let observer = mock.observer();
    let clock = NoopClock::new(0xBEEF);
    let (hotplug, _hp_ctrl) = MockHotplug::new();
    let handle = HardwareWorker::spawn(mock, clock.clone(), hotplug);

    handle.probe();
    assert!(matches!(
        handle.recv_event_timeout(Duration::from_secs(2)),
        Some(HardwareEvent::ConnectionChanged(
            HardwareConnection::Connected(_)
        ))
    ));

    let mut custom = Lighting::factory_default();
    custom.effect = LightingEffect::Custom;
    custom.brightness = 4;
    custom
        .per_key
        .set(PhysicalKey::Enter, RgbColor::new(0x38, 0xBD, 0xF8));
    custom
        .per_key
        .set(PhysicalKey::W, RgbColor::new(0xF4, 0x3F, 0x5E));

    // Debounced Live Preview coalesces and sends 8x 0x09 + 1x 0x07 (type=10, ms=0)
    handle.preview_lighting(custom.clone(), PreviewMode::Debounced);
    clock.advance(LIVE_PREVIEW_DEBOUNCE);
    assert_eq!(
        handle.recv_event_timeout(Duration::from_secs(2)),
        Some(HardwareEvent::LivePreviewSent)
    );

    let after_preview = observer.recorded_reports();
    assert_eq!(after_preview.len(), 2 + 9); // 0x0D, 0x0A + 8x 0x09 + 0x07
    let preview_seq = &after_preview[2..];
    for (n, pkt) in preview_seq[..8].iter().enumerate() {
        assert_eq!(pkt[1], Opcode::PerKeyRgb.wire_byte());
        assert_eq!(pkt[4], n as u8);
    }
    assert_eq!(&preview_seq[4][30..33], &[0x38, 0xBD, 0xF8]); // ISO Enter (3,14) pos 80
    assert_eq!(&preview_seq[2][36..39], &[0xF4, 0x3F, 0x5E]); // W (2,2) pos 46
    for &unused_pos in &UNUSED_SLOTS {
        let pkt = usize::from(unused_pos) / 18;
        let offset = 6 + (usize::from(unused_pos) % 18) * 3;
        assert_eq!(&preview_seq[pkt][offset..offset + 3], &[0, 0, 0]);
    }
    let p07 = preview_seq[8];
    assert_eq!(p07[1], Opcode::Lighting.wire_byte());
    assert_eq!(p07[6], 10);
    assert_eq!(p07[7], 4);
    assert_eq!(p07[16], 0);
    assert_eq!(&p07[62..64], &[0x00, 0x00]);

    // Full Apply writes 8x 0x09 + 1x 0x07 cleanly
    handle.apply_lighting(custom);
    assert_eq!(
        handle.recv_event_timeout(Duration::from_secs(2)),
        Some(HardwareEvent::ApplyStarted)
    );
    assert_eq!(
        handle.recv_event_timeout(Duration::from_secs(2)),
        Some(HardwareEvent::ApplySucceeded)
    );
    let after_apply = observer.recorded_reports();
    assert_eq!(after_apply.len(), 2 + 9 + 9);
    let apply_seq = &after_apply[11..];
    for (n, pkt) in apply_seq[..8].iter().enumerate() {
        assert_eq!(pkt[1], Opcode::PerKeyRgb.wire_byte());
        assert_eq!(pkt[4], n as u8);
    }
    assert_eq!(apply_seq[8][1], Opcode::Lighting.wire_byte());
    assert_eq!(apply_seq[8][6], 10);
    assert_eq!(&apply_seq[8][62..64], &[0x00, 0x00]);

    handle.shutdown();
}

#[test]
fn custom_per_key_write_failure_closes_handle_immediately() {
    let mock = MockHidTransport::connected_hailstorm("/dev/hidraw6");
    let observer = mock.observer();
    let mut session = KeyboardSession::new(mock, NoopClock::new(0x0001));
    session.probe().expect("probe ok");

    let mut custom = Lighting::factory_default();
    custom.effect = LightingEffect::Custom;
    custom
        .per_key
        .set(PhysicalKey::Esc, RgbColor::new(0xFF, 0xFF, 0xFF));

    observer.fail_next_write("EIO: disconnect during 0x09");
    let err = session
        .apply_lighting(&custom)
        .expect_err("must error on failed 0x09 write");
    assert!(matches!(err, HidError::Io(_)));
    assert!(
        !observer.is_open(),
        "HID handle must close immediately on 0x09 write failure"
    );
}
