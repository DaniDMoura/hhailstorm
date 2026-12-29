#![cfg(feature = "hardware-tests")]

//! Double-gated read-only physical-Keyboard smoke test (`--features hardware-tests` + `#[ignore]`).
//!
//! Sends ONLY the verified read-only `0x0D` firmware query and `0x0A` supported-effects query.
//! Zero mutating writes (`0x07`, `0x09`, `0x18`, `0x19`) are ever transmitted.
//!
//! Run manually with a physical Husky Hailstorm 65% ABNT2 attached:
//! ```text
//! cargo test -p openhailstorm-hid --features hardware-tests -- --ignored --nocapture
//! ```

use openhailstorm_core::domain::LightingEffect;
use openhailstorm_hid::hidraw::HidrawAdapter;
use openhailstorm_hid::session::KeyboardSession;
use openhailstorm_hid::transport::SystemClock;

#[test]
#[ignore = "requires a physical Husky Hailstorm 65% ABNT2 keyboard connected via USB"]
fn physical_keyboard_read_only_probe_0x0d_and_0x0a() {
    let mut session = KeyboardSession::new(HidrawAdapter::new(), SystemClock);
    let info = session
        .probe()
        .expect("read-only 0x0D/0x0A probe against physical Keyboard should succeed");

    println!(
        "path={} firmware={:?} effects={} bright_steps={} speed_steps={}",
        info.path,
        info.firmware.raw_csv,
        info.capabilities.effects.len(),
        info.capabilities.bright_steps,
        info.capabilities.speed_steps
    );

    assert!(
        info.path.starts_with("/dev/hidraw"),
        "expected /dev/hidraw* path, got {}",
        info.path
    );
    assert!(!info.firmware.raw_csv.is_empty());
    assert!(!info.firmware.model.is_empty());
    assert!(!info.capabilities.effects.is_empty());
    assert!(
        info.capabilities.effects.contains(&LightingEffect::Static),
        "expected 0x0A capabilities to include Static"
    );
    assert!(
        info.capabilities.effects.contains(&LightingEffect::Wave),
        "expected 0x0A capabilities to include Wave"
    );
    assert!(info.capabilities.bright_steps > 0);
    assert!(info.capabilities.speed_steps > 0);

    session.disconnect();
    assert!(!session.is_open());
}
