//! Single low-level hardware I/O seam (`HidTransport`) and deterministic `Clock` trait.

use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use openhailstorm_core::protocol::{
    EffectsCapabilities, FirmwareInfo, Opcode, REPORT_LEN, VerifiedReport,
};
use thiserror::Error;

/// Maximum permitted blocking read timeout on the vendor HID control interface.
pub const MAX_READ_TIMEOUT: Duration = Duration::from_millis(300);

/// Canonical Linux `udev` rule filename sorted before `73-seat-late.rules` (ADR-0004).
pub const UDEV_RULE_FILENAME: &str = "69-openhailstorm.rules";

/// Canonical Linux `udev` rule granting non-root seat-ACL access to Husky Hailstorm `hidraw`.
pub const UDEV_RULE: &str = r#"SUBSYSTEM=="hidraw", ATTRS{idVendor}=="4a4c", ATTRS{idProduct}=="e987", MODE="0660", TAG+="uaccess""#;

/// Formats the self-contained shell command installing a `udev` rule into `/etc/udev/rules.d/`.
fn format_udev_setup_command(rule: &str) -> String {
    format!(
        "echo '{rule}' | sudo tee /etc/udev/rules.d/{UDEV_RULE_FILENAME} >/dev/null && sudo udevadm control --reload-rules && sudo udevadm trigger --subsystem-match=hidraw"
    )
}

/// Self-contained shell command installing `UDEV_RULE` into `/etc/udev/rules.d/` and reloading.
pub fn udev_setup_command() -> String {
    format_udev_setup_command(UDEV_RULE)
}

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

    pub fn setup_command(&self) -> String {
        format_udev_setup_command(self.udev_rule)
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
    #[error("invalid profile configuration: {0}")]
    InvalidProfile(String),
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

/// Time seam for deterministic `0x07` `ms` timestamps, inter-packet pacing, and Live Preview debounce.
pub trait Clock: Send + Sync + 'static {
    fn sleep(&self, duration: Duration);
    fn epoch_ms_low16(&self) -> u16;
    /// Monotonic clock reading used for Live Preview debounce deadlines.
    fn now(&self) -> Duration;

    /// Real wall-clock wait cap for a remaining debounce interval.
    ///
    /// Production clocks return `Some(remaining)` so the worker blocks until the deadline.
    /// Virtual test clocks return `None` and wake the worker explicitly via `set_waker`.
    fn real_wait_for(&self, remaining: Duration) -> Option<Duration> {
        Some(remaining)
    }

    /// Registers a wakeup callback invoked when a virtual test clock advances.
    fn set_waker(&self, _waker: Arc<dyn Fn() + Send + Sync>) {}
}

impl<C: Clock> Clock for Arc<C> {
    fn sleep(&self, duration: Duration) {
        (**self).sleep(duration);
    }

    fn epoch_ms_low16(&self) -> u16 {
        (**self).epoch_ms_low16()
    }

    fn now(&self) -> Duration {
        (**self).now()
    }

    fn real_wait_for(&self, remaining: Duration) -> Option<Duration> {
        (**self).real_wait_for(remaining)
    }

    fn set_waker(&self, waker: Arc<dyn Fn() + Send + Sync>) {
        (**self).set_waker(waker);
    }
}

/// Production wall-clock implementation.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

static MONOTONIC_ORIGIN: OnceLock<Instant> = OnceLock::new();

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

    fn now(&self) -> Duration {
        MONOTONIC_ORIGIN.get_or_init(Instant::now).elapsed()
    }
}
