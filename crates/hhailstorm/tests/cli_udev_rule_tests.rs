use std::process::Command;

use hhailstorm::platform::SingleInstanceLock;
use hhailstorm_hid::transport::UDEV_RULE;
use tempfile::TempDir;

#[test]
fn print_udev_rule_prints_canonical_rule_and_exits_zero_without_gui_or_lock_conflict() {
    let runtime_dir = TempDir::new().unwrap();
    let lock_path = runtime_dir.path().join("hhailstorm.lock");
    let _held = SingleInstanceLock::acquire_at(&lock_path).expect("hold primary lock");

    let output = Command::new(env!("CARGO_BIN_EXE_hhailstorm"))
        .arg("--print-udev-rule")
        .env("XDG_RUNTIME_DIR", runtime_dir.path())
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .expect("spawn hhailstorm --print-udev-rule");

    assert_eq!(
        output.status.code(),
        Some(0),
        "expected exit 0, stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        output.stderr.is_empty(),
        "expected empty stderr, got: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(
        stdout,
        "SUBSYSTEM==\"hidraw\", ATTRS{idVendor}==\"4a4c\", ATTRS{idProduct}==\"e987\", MODE=\"0660\", TAG+=\"uaccess\"\n"
    );
    assert_eq!(stdout.trim_end(), UDEV_RULE);
}
