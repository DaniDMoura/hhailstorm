//! Single low-level hardware I/O seam (`HidTransport`) and deterministic `Clock` trait.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use hhailstorm_core::protocol::{
    EffectsCapabilities, FirmwareInfo, Opcode, REPORT_LEN, VerifiedReport,
};
use thiserror::Error;

/// Maximum permitted blocking read timeout on the vendor HID control interface.
pub const MAX_READ_TIMEOUT: Duration = Duration::from_millis(300);

/// Canonical Linux `udev` rule granting non-root seat-ACL access to Husky Hailstorm `hidraw`.
pub const UDEV_RULE: &str = r#"SUBSYSTEM=="hidraw", ATTRS{idVendor}=="4a4c", ATTRS{idProduct}=="e987", MODE="0660", TAG+="uaccess""#;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UdevDiagnostic {
    pub device_path: String,
    pub udev_rule: &'static str,
}

impl UdevDiagnostic {
    pub fn new(device_path: impl Into<String>) -> Self {
        Self {
            device_path: device_path.into(),
            udev_rule: UDEV_RULE,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceInfo {
    pub path: String,
    pub firmware: FirmwareInfo,
    pub capabilities: EffectsCapabilities,
}

/// Host hardware connectivity state, orthogonal to domain `SyncState` (ADR-0005).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HardwareConnection {
    Disconnected,
    PermissionDenied(UdevDiagnostic),
    Connected(DeviceInfo),
}

#[derive(Debug, Error)]
pub enum HidError {
    #[error("Husky Hailstorm keyboard not connected")]
    Disconnected,
    #[error("permission denied opening {} (udev rule required)", .0.device_path)]
    PermissionDenied(UdevDiagnostic),
    #[error("invalid read timeout {0:?}: must be in 1ms..=300ms")]
    InvalidTimeout(Duration),
    #[error("refused unverified wire opcode 0x{0:02X}")]
    UnverifiedOpcode(u8),
    #[error("timed out waiting for reply to opcode 0x{:02X}", opcode.wire_byte())]
    Timeout { opcode: Opcode },
    #[error("unexpected reply for opcode 0x{:02X}", opcode.wire_byte())]
    UnexpectedReply { opcode: Opcode },
    #[error("HID I/O error: {0}")]
    Io(String),
}

/// Validates that a read timeout is strictly positive and `<= 300 ms`.
pub fn validate_read_timeout(timeout: Duration) -> Result<i32, HidError> {
    if timeout.is_zero() || timeout > MAX_READ_TIMEOUT {
        return Err(HidError::InvalidTimeout(timeout));
    }
    let millis = timeout.as_millis();
    i32::try_from(millis).map_err(|_| HidError::InvalidTimeout(timeout))
}

/// Single hardware I/O seam beneath `KeyboardSession`.
///
/// Accepts ONLY opaque `VerifiedReport` values so unverified opcodes cannot cross the boundary.
pub trait HidTransport: Send + 'static {
    /// Detects the Husky Hailstorm control interface (`4A4C:E987`, iface 2) and opens it.
    fn detect_and_open(&mut self) -> Result<String, HidError>;

    /// Returns true if an active device handle is currently open.
    fn is_open(&self) -> bool;

    /// Writes a single 64-byte verified Output Report.
    fn write_report(&mut self, report: &VerifiedReport) -> Result<(), HidError>;

    /// Reads one 64-byte Input Report with a strictly positive timeout `<= 300 ms`.
    /// Returns `Ok(None)` on timeout.
    fn read_report(&mut self, timeout: Duration) -> Result<Option<[u8; REPORT_LEN]>, HidError>;

    /// Non-blocking drain (`read_timeout(0)` loop) of all queued unread Input Reports.
    fn drain_input(&mut self) -> Result<usize, HidError>;

    /// Immediately closes any open HID handle.
    fn close(&mut self);
}

/// Time seam for deterministic `0x07` `ms` timestamps and inter-packet pacing in tests.
pub trait Clock: Send + Sync + 'static {
    fn sleep(&self, duration: Duration);
    fn epoch_ms_low16(&self) -> u16;
}

/// Production wall-clock implementation.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn sleep(&self, duration: Duration) {
        std::thread::sleep(duration);
    }

    fn epoch_ms_low16(&self) -> u16 {
        let millis = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        (millis & 0xFFFF) as u16
    }
}
