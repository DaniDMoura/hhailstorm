//! Deep `KeyboardSession` module encapsulating handshake probing and Lighting Apply.
//!
//! Invariant: any `HidError` closes the underlying `HidTransport` handle before returning.

use std::time::Duration;

use hhailstorm_core::domain::{Lighting, LightingEffect, Profile};
use hhailstorm_core::protocol::{
    EffectsCapabilities, FirmwareInfo, VerifiedReport, encode_effects_query, encode_firmware_query,
    encode_layer_bindings, encode_lighting, encode_per_key_rgb, parse_effects_reply,
    parse_firmware_reply,
};

use crate::transport::{Clock, DeviceInfo, HidError, HidTransport, MAX_READ_TIMEOUT};

const MAX_QUERY_READ_ATTEMPTS: usize = 4;
const INTER_PER_KEY_SLEEP: Duration = Duration::from_millis(2);
const PRE_CUSTOM_0X07_SLEEP: Duration = Duration::from_millis(5);
const POST_LIGHTING_SLEEP: Duration = Duration::from_millis(30);
pub const LAYER_PACKET_PACING: Duration = Duration::from_millis(10);

pub struct KeyboardSession<T: HidTransport, C: Clock> {
    transport: T,
    clock: C,
}

impl<T: HidTransport, C: Clock> KeyboardSession<T, C> {
    pub fn new(transport: T, clock: C) -> Self {
        Self { transport, clock }
    }

    pub fn is_open(&self) -> bool {
        self.transport.is_open()
    }

    pub fn disconnect(&mut self) {
        self.transport.close();
    }

    /// Detects and opens the Keyboard, then probes firmware (`0x0D`) and capabilities (`0x0A`)
    /// without writing any configuration to onboard memory.
    pub fn probe(&mut self) -> Result<DeviceInfo, HidError> {
        let path = self.transport.detect_and_open()?;

        let result = (|| -> Result<DeviceInfo, HidError> {
            let firmware = self.query_firmware()?;
            let capabilities = self.query_effects()?;
            Ok(DeviceInfo {
                path,
                firmware,
                capabilities,
            })
        })();

        if result.is_err() {
            self.transport.close();
        }
        result
    }

    /// Writes a Lighting Live Preview sequence without performing a full Apply:
    /// - `Custom (10)`: 8× `0x09` Per-Key RGB packets + `0x07` (`type = 10, ms = 0`)
    /// - All other effects: standalone `0x07` packet
    pub fn preview_lighting(&mut self, lighting: &Lighting) -> Result<(), HidError> {
        self.write_lighting_sequence(lighting)
    }

    /// Writes the verified Lighting sequence (`0x09` + `0x07` for `Custom`, or `0x07`) and waits 30 ms.
    pub fn apply_lighting(&mut self, lighting: &Lighting) -> Result<(), HidError> {
        self.write_lighting_sequence(lighting)?;
        self.clock.sleep(POST_LIGHTING_SLEEP);
        Ok(())
    }

    /// Full Profile Apply: writes Lighting (`0x09` + `0x07` for `Custom`, or `0x07`) + 30 ms,
    /// then all 10 `0x18` packets for Base Layer (`LAYER = 0`) and all 10 `0x18` packets for
    /// FN Layer (`LAYER = 2`) paced at `10 ms` per packet, followed by a mandatory non-blocking
    /// `drain_input` loop to clear the 20 queued `0x18` unread input reports.
    pub fn apply_profile(&mut self, profile: &Profile) -> Result<(), HidError> {
        if !self.transport.is_open() {
            return Err(HidError::Disconnected);
        }

        let layer_reports = encode_layer_bindings(&profile.layers)
            .map_err(|err| HidError::InvalidProfile(err.to_string()));
        let layer_reports = match layer_reports {
            Ok(reports) => reports,
            Err(err) => {
                self.transport.close();
                return Err(err);
            }
        };

        self.apply_lighting(&profile.lighting)?;

        let result = (|| -> Result<(), HidError> {
            for report in &layer_reports {
                self.transport.write_report(report)?;
                self.clock.sleep(LAYER_PACKET_PACING);
            }
            let _drained = self.transport.drain_input()?;
            Ok(())
        })();

        if result.is_err() {
            self.transport.close();
        }
        result
    }

    fn write_lighting_sequence(&mut self, lighting: &Lighting) -> Result<(), HidError> {
        if !self.transport.is_open() {
            return Err(HidError::Disconnected);
        }

        if lighting.effect == LightingEffect::Custom {
            let packets = encode_per_key_rgb(&lighting.per_key);
            for report in &packets {
                if let Err(err) = self.transport.write_report(report) {
                    self.transport.close();
                    return Err(err);
                }
                self.clock.sleep(INTER_PER_KEY_SLEEP);
            }
            self.clock.sleep(PRE_CUSTOM_0X07_SLEEP);
        }

        let report = encode_lighting(lighting, self.clock.epoch_ms_low16());
        if let Err(err) = self.transport.write_report(&report) {
            self.transport.close();
            return Err(err);
        }

        Ok(())
    }

    fn query_firmware(&mut self) -> Result<FirmwareInfo, HidError> {
        self.query_report(encode_firmware_query(), parse_firmware_reply)
    }

    fn query_effects(&mut self) -> Result<EffectsCapabilities, HidError> {
        self.query_report(encode_effects_query(), parse_effects_reply)
    }

    fn query_report<R>(
        &mut self,
        report: VerifiedReport,
        parse: impl Fn(&[u8]) -> Option<R>,
    ) -> Result<R, HidError> {
        let opcode = report.opcode();
        self.transport.drain_input()?;
        self.transport.write_report(&report)?;

        for _ in 0..MAX_QUERY_READ_ATTEMPTS {
            let Some(raw) = self.transport.read_report(MAX_READ_TIMEOUT)? else {
                return Err(HidError::Timeout { opcode });
            };
            if let Some(parsed) = parse(&raw) {
                return Ok(parsed);
            }
        }

        Err(HidError::UnexpectedReply { opcode })
    }
}
