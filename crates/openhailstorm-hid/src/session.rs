//! Deep `KeyboardSession` module encapsulating handshake probing and Lighting Apply.
//!
//! Invariant: any `HidError` closes the underlying `HidTransport` handle before returning.

use std::time::Duration;

use openhailstorm_core::domain::{Lighting, LightingEffect, MacroLibrary, Profile};
use openhailstorm_core::protocol::{
    EffectsCapabilities, FirmwareInfo, Opcode, VerifiedReport, encode_effects_query,
    encode_firmware_query, encode_layer_bindings, encode_lighting, encode_per_key_rgb,
    is_macro_ack, pack_profile_macros, parse_effects_reply, parse_firmware_reply,
};

use crate::transport::{Clock, DeviceInfo, HidError, HidTransport, MAX_READ_TIMEOUT};

const MAX_QUERY_READ_ATTEMPTS: usize = 4;
const INTER_PER_KEY_SLEEP: Duration = Duration::from_millis(2);
const PRE_CUSTOM_0X07_SLEEP: Duration = Duration::from_millis(5);
const POST_LIGHTING_SLEEP: Duration = Duration::from_millis(30);
pub const LAYER_PACKET_PACING: Duration = Duration::from_millis(10);
pub const MACRO_ACK_MAX_ATTEMPTS: usize = 4;
pub const MACRO_ACK_TIMEOUT: Duration = Duration::from_millis(100);
const MAX_NON_ACK_POLLS_PER_ATTEMPT: usize = 32;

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

    /// Full Profile Apply:
    /// 1. Pre-validates and encodes `0x18` Layers and `0x19` Macro Slots (active `0..used` +
    ///    unused zero-clears `used..10`) before sending any USB packets.
    /// 2. Writes Lighting (`0x09` + `0x07` for `Custom`, or `0x07`) + 30 ms.
    /// 3. Writes active `0x19` Macro Slots (`0..used`) with mandatory pre-write `drain_input`
    ///    and up to 4 retries (`100 ms` per attempt) waiting strictly for `r[1] == 0x19`.
    /// 4. Writes all 20 `0x18` packets (Base Layer then FN Layer) paced at `10 ms` per packet,
    ///    then drains the 20 queued unread `0x18` input reports.
    /// 5. Zero-clears unused `0x19` Macro Slots (`used..10`) with the same `drain_input` +
    ///    4-retry `r[1] == 0x19` ACK validation.
    pub fn apply_profile(
        &mut self,
        profile: &Profile,
        macros: &MacroLibrary,
    ) -> Result<(), HidError> {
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

        let packed_macros = pack_profile_macros(&profile.layers, macros)
            .map_err(|err| HidError::InvalidProfile(err.to_string()));
        let packed_macros = match packed_macros {
            Ok(packed) => packed,
            Err(err) => {
                self.transport.close();
                return Err(err);
            }
        };

        self.apply_lighting(&profile.lighting)?;

        let result = (|| -> Result<(), HidError> {
            for active in &packed_macros.active_slots {
                for report in &active.packets {
                    self.write_macro_report(report)?;
                }
            }

            for report in &layer_reports {
                self.transport.write_report(report)?;
                self.clock.sleep(LAYER_PACKET_PACING);
            }
            let _drained = self.transport.drain_input()?;

            for clear_slot in &packed_macros.clear_slots {
                for report in clear_slot {
                    self.write_macro_report(report)?;
                }
            }
            Ok(())
        })();

        if result.is_err() {
            self.transport.close();
        }
        result
    }

    /// Writes the complete verified software **Factory Reset** baseline to the **Keyboard**:
    /// `0x07` (`Wave`) → 30 ms sleep → 20× `0x18` (Base + FN factory layers, 10 ms pacing)
    /// → mandatory input drain → 50× `0x19` zero-clears for all 10 **Macro Slots** with
    /// 4-retry `100 ms` `r[1] == 0x19` ACK validation.
    pub fn factory_reset(&mut self) -> Result<(), HidError> {
        let factory = Profile::factory_default("Factory");
        self.apply_profile(&factory, &MacroLibrary::default())
    }

    fn write_macro_report(&mut self, report: &VerifiedReport) -> Result<(), HidError> {
        for _attempt in 0..MACRO_ACK_MAX_ATTEMPTS {
            self.transport.drain_input()?;
            self.transport.write_report(report)?;

            let deadline = self.clock.now() + MACRO_ACK_TIMEOUT;
            for _ in 0..MAX_NON_ACK_POLLS_PER_ATTEMPT {
                let now = self.clock.now();
                if now >= deadline {
                    break;
                }
                let remaining = (deadline - now).min(MACRO_ACK_TIMEOUT);
                if remaining < Duration::from_millis(1) {
                    break;
                }
                let Some(raw) = self.transport.read_report(remaining)? else {
                    break;
                };
                if is_macro_ack(&raw) {
                    return Ok(());
                }
            }
        }

        Err(HidError::Timeout {
            opcode: Opcode::Macro,
        })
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
