use std::time::Duration;

use hhailstorm_core::domain::{ColorMode, Lighting, LightingEffect, RgbColor};
use hhailstorm_core::protocol::Opcode;
use hhailstorm_hid::mock::{MockHidTransport, NoopClock};
use hhailstorm_hid::session::KeyboardSession;
use hhailstorm_hid::transport::{HardwareConnection, HidError, HidTransport, UdevDiagnostic};
use hhailstorm_hid::worker::{HardwareEvent, HardwareWorker};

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
    let handle = HardwareWorker::spawn(mock, NoopClock::new(0x2233));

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
