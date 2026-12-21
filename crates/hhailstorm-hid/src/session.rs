//! Deep `KeyboardSession` module encapsulating handshake probing and Lighting Apply.
//!
//! Invariant: any `HidError` closes the underlying `HidTransport` handle before returning.

use std::time::Duration;

use hhailstorm_core::domain::Lighting;
use hhailstorm_core::protocol::{
    EffectsCapabilities, FirmwareInfo, Opcode, VerifiedReport, encode_effects_query,
    encode_factory_reset, encode_firmware_query, encode_lighting, is_macro_ack,
    parse_effects_reply, parse_firmware_reply,
};

use crate::transport::{Clock, DeviceInfo, HidError, HidTransport, MAX_READ_TIMEOUT};

const MAX_QUERY_READ_ATTEMPTS: usize = 4;
const POST_LIGHTING_SLEEP: Duration = Duration::from_millis(30);
const KEYMAP_PACKET_SLEEP: Duration = Duration::from_millis(10);
const MACRO_ACK_TIMEOUT: Duration = Duration::from_millis(100);
const MACRO_ACK_MAX_ATTEMPTS: usize = 4;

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

    /// Writes a standalone `0x07` global Lighting packet for Live Preview without full Apply.
    pub fn preview_lighting(&mut self, lighting: &Lighting) -> Result<(), HidError> {
        self.write_lighting_report(lighting)
    }

    /// Writes a verified `0x07` global Lighting packet and waits 30 ms.
    pub fn apply_lighting(&mut self, lighting: &Lighting) -> Result<(), HidError> {
        self.write_lighting_report(lighting)?;
        self.clock.sleep(POST_LIGHTING_SLEEP);
        Ok(())
    }

    /// Writes the complete verified software **Factory Reset** baseline to the **Keyboard**:
    /// `0x07` (`Wave`) → 30 ms sleep → 20× `0x18` (Base + FN factory layers, 10 ms pacing)
    /// → mandatory input drain → 50× `0x19` zero-clears for all 10 **Macro Slots** with
    /// 4-retry `100 ms` `r[1] == 0x19` ACK validation.
    pub fn factory_reset(&mut self) -> Result<(), HidError> {
        if !self.transport.is_open() {
            return Err(HidError::Disconnected);
        }

        let packets = encode_factory_reset(self.clock.epoch_ms_low16());
        let result = (|| -> Result<(), HidError> {
            self.transport.write_report(&packets.lighting)?;
            self.clock.sleep(POST_LIGHTING_SLEEP);

            for report in &packets.layer_bindings {
                self.transport.write_report(report)?;
                self.clock.sleep(KEYMAP_PACKET_SLEEP);
            }

            // Mandatory drain after 20× 0x18 packets before any 0x19 ACK exchange.
            self.transport.drain_input()?;

            for report in &packets.macro_clears {
                self.write_macro_packet_with_ack(report)?;
            }

            Ok(())
        })();

        if result.is_err() {
            self.transport.close();
        }
        result
    }

    fn write_macro_packet_with_ack(&mut self, report: &VerifiedReport) -> Result<(), HidError> {
        for _ in 0..MACRO_ACK_MAX_ATTEMPTS {
            self.transport.drain_input()?;
            self.transport.write_report(report)?;

            for _ in 0..MAX_QUERY_READ_ATTEMPTS {
                match self.transport.read_report(MACRO_ACK_TIMEOUT)? {
                    Some(raw) if is_macro_ack(&raw) => return Ok(()),
                    Some(_) => continue,
                    None => break,
                }
            }
        }

        Err(HidError::Timeout {
            opcode: Opcode::Macro,
        })
    }

    fn write_lighting_report(&mut self, lighting: &Lighting) -> Result<(), HidError> {
        if !self.transport.is_open() {
            return Err(HidError::Disconnected);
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
