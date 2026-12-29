//! Production Linux `hidraw` adapter (`hidapi` `linux-native`).
//!
//! Enforces:
//! - Pre-open sysfs inspection of `4A4C:E987` interface 2 to distinguish `EACCES` from disconnect.
//! - Defense-in-depth wire opcode allowlist re-check before every write.
//! - Strictly positive read timeouts `<= 300 ms`.
//! - Immediate handle drop on any error.

use std::ffi::CString;
use std::fs::{self, OpenOptions};
use std::io::ErrorKind;
use std::path::Path;
use std::time::Duration;

use hidapi::{HidApi, HidDevice};
use openhailstorm_core::protocol::{
    CONTROL_INTERFACE, CONTROL_USAGE, CONTROL_USAGE_PAGE, Opcode, PRODUCT_ID, REPORT_LEN,
    VENDOR_ID, VerifiedReport,
};

use crate::transport::{HidError, HidTransport, UdevDiagnostic, validate_read_timeout};

const MAX_DRAIN_REPORTS: usize = 128;

#[derive(Default)]
pub struct HidrawAdapter {
    device: Option<HidDevice>,
    device_path: Option<String>,
}

impl HidrawAdapter {
    pub fn new() -> Self {
        Self::default()
    }
}

impl HidTransport for HidrawAdapter {
    fn detect_and_open(&mut self) -> Result<String, HidError> {
        self.close();

        // Pre-open sysfs scan distinguishes EACCES from Disconnected because hidapi cannot read
        // report descriptors (usage_page/usage) when /dev/hidrawN lacks read/write permissions.
        if let Some(sysfs_path) = find_sysfs_control_hidraw() {
            match OpenOptions::new().read(true).write(true).open(&sysfs_path) {
                Ok(_) => {}
                Err(err) if err.kind() == ErrorKind::PermissionDenied => {
                    return Err(HidError::PermissionDenied(UdevDiagnostic::new(sysfs_path)));
                }
                Err(_) => {}
            }
        }

        let api = HidApi::new().map_err(|e| HidError::Io(e.to_string()))?;
        let candidate = api
            .device_list()
            .find(|info| {
                info.vendor_id() == VENDOR_ID
                    && info.product_id() == PRODUCT_ID
                    && info.interface_number() == CONTROL_INTERFACE
                    && (info.usage_page() == CONTROL_USAGE_PAGE || info.usage_page() == 0)
                    && (info.usage() == CONTROL_USAGE || info.usage() == 0)
            })
            .or_else(|| {
                api.device_list().find(|info| {
                    info.vendor_id() == VENDOR_ID
                        && info.product_id() == PRODUCT_ID
                        && info.interface_number() == CONTROL_INTERFACE
                })
            });

        let Some(info) = candidate else {
            return Err(HidError::Disconnected);
        };

        let path_cstr = info.path();
        let path_str = path_cstr.to_string_lossy().into_owned();

        match api.open_path(path_cstr) {
            Ok(device) => {
                self.device = Some(device);
                self.device_path = Some(path_str.clone());
                Ok(path_str)
            }
            Err(err) => {
                let msg = err.to_string();
                if msg.contains("Permission denied") || msg.contains("EACCES") {
                    Err(HidError::PermissionDenied(UdevDiagnostic::new(path_str)))
                } else {
                    Err(HidError::Io(msg))
                }
            }
        }
    }

    fn is_open(&self) -> bool {
        self.device.is_some()
    }

    fn write_report(&mut self, report: &VerifiedReport) -> Result<(), HidError> {
        let bytes = report.as_bytes();
        // Defense-in-depth runtime allowlist check matching compile-time VerifiedReport invariant.
        match Opcode::from_wire_byte(bytes[1]) {
            Some(op) if op == report.opcode() => {}
            _ => {
                self.close();
                return Err(HidError::UnverifiedOpcode(bytes[1]));
            }
        }

        let Some(device) = self.device.as_ref() else {
            return Err(HidError::Disconnected);
        };

        match device.write(bytes) {
            Ok(written) if written == REPORT_LEN => Ok(()),
            Ok(written) => {
                self.close();
                Err(HidError::Io(format!(
                    "short HID write: expected {REPORT_LEN} bytes, wrote {written}"
                )))
            }
            Err(err) => {
                self.close();
                Err(HidError::Io(err.to_string()))
            }
        }
    }

    fn read_report(&mut self, timeout: Duration) -> Result<Option<[u8; REPORT_LEN]>, HidError> {
        let timeout_ms = match validate_read_timeout(timeout) {
            Ok(ms) => ms,
            Err(err) => {
                self.close();
                return Err(err);
            }
        };

        let Some(device) = self.device.as_ref() else {
            return Err(HidError::Disconnected);
        };

        let mut buf = [0u8; REPORT_LEN];
        match device.read_timeout(&mut buf, timeout_ms) {
            Ok(0) => Ok(None),
            Ok(_) => Ok(Some(buf)),
            Err(err) => {
                self.close();
                Err(HidError::Io(err.to_string()))
            }
        }
    }

    fn drain_input(&mut self) -> Result<usize, HidError> {
        let Some(device) = self.device.as_ref() else {
            return Err(HidError::Disconnected);
        };

        let mut buf = [0u8; REPORT_LEN];
        let mut drained = 0usize;
        for _ in 0..MAX_DRAIN_REPORTS {
            match device.read_timeout(&mut buf, 0) {
                Ok(0) => break,
                Ok(_) => drained += 1,
                Err(err) => {
                    self.close();
                    return Err(HidError::Io(err.to_string()));
                }
            }
        }
        Ok(drained)
    }

    fn close(&mut self) {
        self.device = None;
        self.device_path = None;
    }
}

/// Inspects `/sys/class/hidraw/hidraw*` to find `4A4C:E987` interface 2 (`/dev/hidrawN`).
fn find_sysfs_control_hidraw() -> Option<String> {
    find_sysfs_control_hidraw_in(Path::new("/sys/class/hidraw"))
}

/// Inspects a sysfs `hidraw` class directory to find `4A4C:E987` interface 2 (`/dev/hidrawN`).
pub fn find_sysfs_control_hidraw_in(sysfs_hidraw_dir: &Path) -> Option<String> {
    let entries = fs::read_dir(sysfs_hidraw_dir).ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        let dev_dir = entry.path().join("device");

        let Ok(uevent) = fs::read_to_string(dev_dir.join("uevent")) else {
            continue;
        };
        if !uevent_matches_hailstorm(&uevent) {
            continue;
        }

        let iface_path = fs::canonicalize(&dev_dir)
            .ok()
            .and_then(|canon| canon.parent().map(|p| p.join("bInterfaceNumber")))
            .unwrap_or_else(|| dev_dir.join("../bInterfaceNumber"));
        if is_control_interface(&iface_path) {
            let dev_path = format!("/dev/{name_str}");
            if CString::new(dev_path.as_str()).is_ok() {
                return Some(dev_path);
            }
        }
    }
    None
}

fn uevent_matches_hailstorm(uevent: &str) -> bool {
    let expected = format!("{VENDOR_ID:08X}:{PRODUCT_ID:08X}");
    uevent.lines().any(|line| {
        line.strip_prefix("HID_ID=")
            .map(|val| val.to_ascii_uppercase().contains(&expected))
            .unwrap_or(false)
    })
}

fn is_control_interface(path: &Path) -> bool {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| i32::from_str_radix(s.trim(), 16).ok())
        .map(|iface| iface == CONTROL_INTERFACE)
        .unwrap_or(false)
}
