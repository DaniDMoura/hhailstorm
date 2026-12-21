//! Linux HID transport seam, `hidraw` adapter, deep `KeyboardSession`, and background
//! `HardwareWorker` for the Husky Hailstorm 65% ABNT2 keyboard.

pub mod hidraw;
pub mod hotplug;
#[cfg(any(test, feature = "test-support"))]
pub mod mock;
pub mod session;
pub mod transport;
pub mod worker;
